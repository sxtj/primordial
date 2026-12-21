#!/usr/bin/env python3
"""Did disease evolve better programs, or only different-looking ones? Experiment 10 in RESEARCH.md (stdlib only).

usage: scripts/disguise.py BIN OUT_DIR [THREADS]

Invasion assays (`compute invade`: 400 marked cells, 16 forks, lineage fitness w at t = 20) on runs 0-3 of
runs/long_death (no disease) and runs/disease_same (arm A).
  1. Disease on, into arm A at 40,000: arm A's own winners of 50,000 against hand-made disguises, the dominant of
     30,000 (before disease) with 2 random instructions added. Disguises are kept only if they copy themselves and stop.
  2. Disease off: winners of 50,000 with and without a history of disease, each into the other's population.
     A_d > 0 means the disease-evolved ones are better copiers, net of home advantage (as in Experiment 7).
Snapshots are edited copies (laws swapped, or a population of disguises), so none of this replays a run.
"""
import csv, io, random, re, statistics as st, struct, subprocess, sys
from collections import Counter
from pathlib import Path

BIN, OUT = sys.argv[1], Path(sys.argv[2])
THREADS = sys.argv[3] if len(sys.argv) > 3 else "8"
OFF, ON = Path("runs/long_death"), Path("runs/disease_same")
OPS = b"<>{}-+.,[]"

def read(path):
    d = open(path, "rb").read()
    n, = struct.unpack_from("<Q", d, 8)
    return d[:8], d[16:16 + n].decode(), bytearray(d[16 + n:])  # magic, config, state (memory starts at 24)

def write(path, magic, cfg, state):
    c = cfg.encode()
    path.write_bytes(magic + struct.pack("<Q", len(c)) + c + state)
    return path

def no_disease(src, dst):
    magic, cfg, state = read(src)
    return write(dst, magic, re.sub(r"\[disease\]\n(?:[^\[\n].*\n)*\n?", "", cfg), state)

def canon(cell):
    s = bytes(b for b in cell if b in OPS)
    return min(s, s[::-1])

def profile(path, top):
    out = subprocess.run([BIN, "profile", path, "--top", str(top)], capture_output=True, text=True, check=True).stdout
    return list(csv.DictReader(io.StringIO(out)))

def disguises(run, dst, want=6):
    """A snapshot holding `want` disguised forms of the dominant at 30,000, commonest first."""
    magic, cfg, state = read(OFF / run / "snap_0030000.bin")
    cells = [bytes(state[24 + i:24 + i + 64]) for i in range(0, 4096 * 64, 64)]
    top = Counter(canon(c) for c in cells if any(c)).most_common(1)[0][0]
    base = next(c for c in cells if canon(c) == top and 0 not in c)
    rng, made, seen = random.Random(10), [], {top}
    while len(made) < 60:
        c = bytearray(base)
        for i in rng.sample([i for i, b in enumerate(c) if b not in OPS], 2):
            c[i] = rng.choice(OPS)
        if canon(c) not in seen:
            seen.add(canon(c)); made.append(bytes(c))
    def pack(codes):
        mem = bytearray(4096 * 64); at = 0
        for k, c in enumerate(codes):
            for _ in range(len(codes) + 1 - k):
                mem[at:at + 64] = c; at += 64
        return write(dst, magic, cfg, state[:24] + mem + state[24 + len(mem):])
    good = [r["core"] != "" for r in profile(pack(made), 60)]
    made = [c for c, ok in zip(made, good) if ok]
    print(f"{run}: {sum(good)} of 60 random disguises still copy themselves and stop")
    return pack([base] + made[:want])  # rank 0 = the undisguised ancestor

def invade(tag, present, source, top):
    """Mean w at t = 20 per source rank (paired with the control fork), as in scripts/invasion.py."""
    out = OUT / f"{tag}.csv"
    if not out.exists():
        subprocess.run([BIN, "invade", present, "--from", source, "--top", str(top), "--reps", "16", "--epochs", "20", "--every", "20",
                        "--copies", "400", "--threads", THREADS, "--out", out], check=True, stderr=subprocess.DEVNULL)
    from math import log
    v = {(r["rank"], r["rep"]): log(float(r["marked"]) + 0.5 / 400) for r in csv.DictReader(open(out)) if r["t"] == "20"}
    return [st.mean(w - v["", rep] for (k, rep), w in v.items() if k == str(rank)) for rank in range(top)]

OUT.mkdir(parents=True, exist_ok=True)
a_d = []
for r in range(4):
    run = f"run_{r:04}"
    fake = disguises(run, OUT / f"disguise_{r}.bin")
    now = ON / run / "snap_0040000.bin"
    f = invade(f"fake_{r}", now, fake, 7)
    e = invade(f"evolved_{r}", now, ON / run / "final.bin", 6)
    print(f"  disease on, into arm A at 40,000:  ancestor {f[0]:+.2f}   disguised ancestors {st.mean(f[1:]):+.2f} ({min(f[1:]):+.2f} to {max(f[1:]):+.2f})"
          f"   evolved winners {st.mean(e):+.2f} ({min(e):+.2f} to {max(e):+.2f})")
    old, new = OFF / run / "final.bin", no_disease(ON / run / "final.bin", OUT / f"new_{r}.bin")
    w = {k: st.mean(invade(f"{k}_{r}", p, s, 3)) for k, p, s in (("new_into_old", old, new), ("old_into_old", old, old), ("old_into_new", new, old), ("new_into_new", new, new))}
    a_d.append((w["new_into_old"] - w["old_into_old"]) - (w["old_into_new"] - w["new_into_new"]))
    print("  disease off: " + "  ".join(f"{k} {v:+.2f}" for k, v in w.items()) + f"   A_d {a_d[-1]:+.2f}", flush=True)
print(f"A_d over the 4 runs: mean {st.mean(a_d):+.2f}, sd {st.stdev(a_d):.2f}")
