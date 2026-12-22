#!/usr/bin/env python3
"""Experiment 12 (RESEARCH.md): a disease that matches where each copied byte ends up. Stdlib only.

usage: scripts/net_disease.py BIN gate | same | check | screen | arms RATE | off RATE | handed on|off | near | second | hidden | resist | shield | assay | report [ARM...]

Reuses scripts/method_disease.py (experiment 11). Everything is written under runs/net/. `gate` uses experiment 11's frozen
binary and its law, runs/bin/compute-4ae681d-ec0704e1; the rest need the binary named in runs/net/BIN. `second` also needs
`uv run --with pillow --with numpy python`: it checks the engine's census against a second implementation in Python.
"""
import random, struct, sys
from math import log
from pathlib import Path
from itertools import combinations
from statistics import mean, median, stdev

import method_disease as md
from method_disease import BIN, LD, RUNS, cells_of, census, profile, rows, run, sick, wait

OLD, OUT = md.OUT, Path("runs/net")
md.OUT = OUT  # its helpers write there: never into experiment 11's runs

def cell(s):
    """A program: `0` is a zero byte, `_` a data byte, `8` the byte 8 (data, used as a counter)."""
    return bytes({"0": 0, "_": 32, "8": 8}.get(c, ord(c)) for c in s.ljust(64, "_"))

# Hand-made forward copiers. The counter loop moves the write head 64 bytes on without looking at the partner, `+` restores the
# counter, the copy loop runs to the first zero byte, and the unmatched `]` halts.
WALK = "8[}}}}}}}}-]++++++++[.>}].<]"
FORWARD = {
    "FORWARDS": cell("[}>]<[<]>[.>}].................................................."),  # src/method.rs tests
    "whole": cell(WALK.ljust(63, "_") + "0"),
    "short": cell((WALK + "_" * 8).ljust(64, "0")),
}

def write_cells(src, dst, cells):
    """Snapshot `src` with its memory replaced by `cells`."""
    d = bytearray(Path(src).read_bytes())
    n, = struct.unpack_from("<Q", d, 8)
    mem = b"".join(cells)
    assert len(mem) == 4096 * 64
    d[40 + n:40 + n + len(mem)] = mem
    dst.parent.mkdir(parents=True, exist_ok=True)
    dst.write_bytes(d)
    return dst

def only(src, dst, code):
    """A snapshot that holds 16 copies of `code` and nothing else: a source for `compute invade`."""
    return write_cells(src, dst, [code] * 16 + [bytes(64)] * 4080)

def planted(src, dst, code, copies, seed=0):
    """`src` with `copies` of its non-empty cells, chosen at random, overwritten by `code`."""
    cells = cells_of(src)
    for i in random.Random(seed).sample([i for i, c in enumerate(cells) if any(c)], copies):
        cells[i] = code
    return write_cells(src, dst, cells)

def fitness(tag, present, source, copies, top=1, ts=(20, 50)):
    """Per source rank: {t: (mean paired lineage fitness w, its standard error)}, 16 forks, as method_disease.invade."""
    import subprocess
    out = OUT / "invade" / f"{tag}.csv"
    if not out.exists():
        out.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run([BIN, "invade", present, "--from", source, "--top", str(top), "--reps", "16", "--epochs", str(max(ts)), "--every", "10",
                        "--copies", str(copies), "--threads", "10", "--out", out], check=True, stderr=subprocess.DEVNULL)
    v = {(r["rank"], r["rep"], int(r["t"])): log(float(r["marked"]) + 0.5 / copies) for r in rows(OUT / "invade", f"{tag}.csv")}
    ws = [{t: [w - v["", rep, t] for (k, rep, u), w in v.items() if k == str(rank) and u == t] for t in ts} for rank in range(top)]
    return [{t: (mean(x), stdev(x) / 4) for t, x in w.items()} for w in ws]

def counted(tag, present, code, copies, way, forks=16, ts=(0, 20, 50)):
    """Mean number of cells that copy the `way` at each t after planting: counts hybrids that still copy that way, and does not
    depend on lineage, which two cells swap when each takes the other's code."""
    d = OUT / "planted" / tag
    base = int(rows_epoch(present))
    snap = planted(present, d / "start.bin", code, copies)
    todo = [f for f in range(forks) if not (d / f"{f}" / "final.bin").exists()]
    for i in range(0, len(todo), 6):
        wait([run(snap, d / f"{f}", "--fork", f, "--epochs", base + max(ts), "--set", "output.metrics_every=10") for f in todo[i:i + 6]])
    if way.startswith("net_"):
        return [mean(int(r[way]) for f in range(forks) for r in rows(d / f"{f}") if int(r["epoch"]) == base + t) for t in ts]
    return [mean(census(d / f"{f}", base + t).get(way, 0) for f in range(forks)) for t in ts]

def rows_epoch(path):
    d = Path(path).read_bytes()
    n, = struct.unpack_from("<Q", d, 8)
    return struct.unpack_from("<Q", d, 16 + n)[0]

def gate():
    """Can a forward copier persist when it is handed over? Criterion: runs/net/gate/CRITERION.md, written before the first run."""
    f = lambda w: "  ".join(f"t={t} {m:+.2f} ({s:.2f})" for t, (m, s) in w.items())
    ok = {}
    for k in range(4):
        sickly, cured, hand = (OLD / "invade" / p for p in (f"crash_{k}/final.bin", f"cured_{k}.bin", f"hand_{k}.bin"))
        print(f"## seed {k}", flush=True)
        for law, present in (("on", sickly), ("off", cured)):
            for c in (40, 400):
                for name, w in zip(("unchanged dominant", "double-writer, one end"), fitness(f"gate_hand_{law}_{c}_{k}", present, hand, c, 2)):
                    print(f"disease {law:3} {c:3} copies  {name:22} w {f(w)}", flush=True)
                for name, code in FORWARD.items():
                    src = only(sickly, OUT / "gate" / f"{name}_{k}.bin", code)
                    p, = profile(src, 1)
                    assert (p["solo_first"], p["solo_second"], p["method"]) == ("1", "1", "+1/+1"), p
                    w, = fitness(f"gate_{name}_{law}_{c}_{k}", present, src, c)
                    n = counted(f"gate_{name}_{law}_{c}_{k}", present, code, c, "+1/+1")
                    good = w[20][0] >= 0 and w[50][0] >= 0, n[2] >= n[0]
                    ok[law, c, name, k] = good
                    print(f"disease {law:3} {c:3} copies  {name:22} w {f(w)}   +1/+1 cells at t = 0, 20, 50: {' '.join(f'{x:.1f}' for x in n)}   w>=0 {good[0]}, count held {good[1]}", flush=True)
    for (law, c, name) in dict.fromkeys(k[:3] for k in ok):
        g = [ok[law, c, name, k] for k in range(4)]
        print(f"disease {law}, {c} copies, {name}: w >= 0 in {sum(a for a, _ in g)} of 4 seeds, count held in {sum(b for _, b in g)}, both in {sum(a and b for a, b in g)}")

NET = {"rate": 1.0, "start": 30000, "target": '"net"'}

def same():
    """Older laws replayed with this binary: state hashes against the stored runs. Then the cost of the new law."""
    import time
    old = {"disease_same": Path("runs/disease_same"), "method A": OLD / "A", "long_death": LD}
    jobs = {(t, k): d / f"start_{k}.bin" if t == "method A" else d / RUNS[k] / "snap_0030000.bin" for t, d in old.items() for k in (0, 2)}
    wait([run(p, OUT / "same" / f"{t.replace(' ', '_')}_{k}", "--epochs", 30300) for (t, k), p in jobs.items()])
    for t, k in jobs:
        h = {r["epoch"]: r["hash"] for r in rows(old[t] / RUNS[k])}
        mine = [(r["epoch"], r["hash"] == h[r["epoch"]]) for r in rows(OUT / "same" / f"{t.replace(' ', '_')}_{k}") if r["epoch"] in h]
        print(t, RUNS[k], "same hash at", mine, flush=True)
    for name, law in (("no disease", None), ("method", {**NET, "target": '"method"'}), ("net", NET)):
        snaps = [sick(LD / n / "snap_0030000.bin", OUT / "same" / f"time_{k}.bin", law) for k, n in enumerate(RUNS)]
        t = time.time()
        wait([run(s, OUT / "same" / f"time_{k}", "--epochs", 30400) for k, s in enumerate(snaps)])
        print(f"{name}: {(time.time() - t) / 400 * 1000:.1f} ms per epoch, 4 runs side by side", flush=True)

def check():
    """The gate's invasions again, in worlds crashed by the new law: the double-writer should have lost its advantage."""
    f = lambda w: "  ".join(f"t={t} {m:+.2f} ({s:.2f})" for t, (m, s) in w.items())
    wait([run(sick(LD / n / "snap_0030000.bin", OUT / "check" / f"crash_{k}.bin", NET), OUT / "check" / f"crash_{k}", "--epochs", 30100) for k, n in enumerate(RUNS)])
    for k in range(4):
        present, hand = OUT / "check" / f"crash_{k}" / "final.bin", OLD / "invade" / f"hand_{k}.bin"
        print(f"## seed {k}", flush=True)
        if not k:
            print([(p["method"], p["net"]) for p in profile(hand, 3)])
        for c in (40, 400):
            for name, w in zip(("unchanged dominant", "one end doubled", "both ends doubled"), fitness(f"check_hand_{c}_{k}", present, hand, c, 3)):
                print(f"{c:3} copies  {name:20} w {f(w)}", flush=True)
            for name in ("whole", "short"):
                w, = fitness(f"check_{name}_{c}_{k}", present, OUT / "gate" / f"{name}_{k}.bin", c)
                n = counted(f"check_{name}_{c}_{k}", present, FORWARD[name], c, "net_forward")
                print(f"{c:3} copies  {name:20} w {f(w)}   forward cells at t = 0, 20, 50: {' '.join(f'{x:.0f}' for x in n)}", flush=True)

def nets(d, lo, hi):
    """Shares of occupied cells per arrangement over lo < epoch <= hi: (mirrored, forward, other, none)."""
    r = [x for x in rows(d) if lo < int(x["epoch"]) <= hi]
    n = max(sum(int(x["occupied"]) for x in r), 1)
    return [sum(int(x[c]) for x in r) / n for c in ("net_mirrored", "net_forward", "net_other", "net_none")]

def say(d, lo, hi):
    r = rows(d)
    peak = max(r, key=lambda x: int(x["net_forward"]) + int(x["net_other"]))
    return "mirrored {:.1%} forward {:.2%} other {:.2%} none {:.1%}".format(*nets(d, lo, hi)) + f"  (most forward + other: {peak['net_forward']} + {peak['net_other']} at {peak['epoch']})"

def screen():
    """Survival as in experiment 11 (`survived`): live cells in every row of the last 500 of 3,000 epochs."""
    jobs = [(rate, k) for rate in md.RATES for k in range(4)]
    snaps = [sick(LD / RUNS[k] / "snap_0030000.bin", OUT / "screen" / f"r{rate}_{k}.bin", {**NET, "rate": rate}) for rate, k in jobs]
    for i in (0, 8):
        wait([run(s, s.with_suffix(""), "--epochs", 33000, "--set", "output.metrics_every=20", "--set", "output.snapshot_every=500") for s in snaps[i:i + 8]])
    for (rate, k), s in zip(jobs, snaps):
        print(f"rate {rate} run {k}: {md.describe(s.with_suffix(''))}\n      {say(s.with_suffix(''), 32000, 33000)}", flush=True)

def arms():
    """Full runs, 30,000 to 50,000: none, A (the new disease at RATE), C (random pairs, one rate matched to A's mean deaths over 31,000-50,000)."""
    go = lambda arm, law, *args: [run(sick(LD / n / "snap_0030000.bin", OUT / arm / f"start_{k}.bin", law), OUT / arm / n, *args) for k, n in enumerate(RUNS)]
    deaths = lambda arm, lo, hi: mean(int(x["disease_deaths"]) for n in RUNS for x in rows(OUT / arm / n) if lo < int(x["epoch"]) <= hi)
    wait(go("none", None) + go("A", {**NET, "rate": float(sys.argv[3])}))
    target, rate = deaths("A", 31000, 50000), 0.5
    for _ in range(6):
        wait(go("cal_c", {**NET, "rate": rate, "target": '"random"'}, "--epochs", 31000, "--set", "output.metrics_every=10"))
        got = deaths("cal_c", 30200, 31000)
        print(f"C: rate {rate:.4f} kills {got:.1f} per epoch, A {target:.1f}", flush=True)
        if abs(got / target - 1) < 0.01:
            break
        rate = min(1.0, rate * target / got)
    wait(go("C", {**NET, "rate": rate, "target": '"random"'}))
    print("C: realised", deaths("C", 31000, 50000), "A", target)

def off():
    """B: arm A with the disease ending at 40,000."""
    wait([run(sick(OUT / "A" / n / "snap_0040000.bin", OUT / "B" / f"start_{k}.bin", {**NET, "rate": float(sys.argv[3]), "end": 40000}), OUT / "B" / n) for k, n in enumerate(RUNS)])

def near():
    """Seed 1 only: its winners have mutants that copy forwards (found by examples/net_escapes.rs, one per line in hex). Do they spread when 400
    cells are overwritten with a mix of them, in the crashed world and in the healthy one?"""
    codes = [bytes.fromhex(x) for x in (OUT / "near" / "forward_mutants_run1.txt").read_text().split()]
    for tag, p in (("crashed, disease on", OUT / "check" / "crash_1" / "final.bin"), ("healthy, no disease", LD / RUNS[1] / "snap_0030000.bin")):
        cells, base, d = cells_of(p), rows_epoch(p), OUT / "near" / tag.split(",")[0]
        for j, i in enumerate(random.Random(0).sample([i for i, c in enumerate(cells) if any(c)], 400)):
            cells[i] = codes[j % len(codes)]
        snap = write_cells(p, d / "start.bin", cells)
        for i in (0, 4, 8, 12):
            wait([run(snap, d / f"{f}", "--fork", f, "--epochs", base + 50, "--set", "output.metrics_every=10") for f in range(i, i + 4)])
        n = {t: [int(r["net_forward"]) for f in range(16) for r in rows(d / f"{f}") if int(r["epoch"]) == base + t] for t in range(0, 51, 10)}
        print(f"{len(codes)} mutants, {tag}: forward cells, mean (max) of 16 forks", {t: f"{mean(v):.1f} ({max(v)})" for t, v in n.items()}, flush=True)
        if "crashed" in tag:
            wait([run(snap, d / f"long_{f}", "--fork", f, "--epochs", base + 500, "--set", "output.metrics_every=50") for f in range(4)])
            print("   4 of the forks to 500 epochs:", [[int(r["net_forward"]) for r in rows(d / f"long_{f}")] for f in range(4)], flush=True)

KNOWN = {}

def net_of(cell):
    """src/net.rs again, on the Python machine of scripts/day4_clips.py."""
    from day4_clips import collide
    if cell in KNOWN:
        return KNOWN[cell]
    for cap in (1500, 8192):
        log, origin, source = collide(cell, bytes(64), cap), list(range(128)), {}
        for _, _, h0, h1, op, _ in log:
            if op in ".,":
                a, b = (h0, h1) if op == "." else (h1, h0)
                origin[b] = origin[a]
                if b >= 64:
                    source[b] = origin[b]
        w = sorted((b, a) for b, a in source.items() if a < 64)
        n = [0, 0, 0]
        for (b0, a0), (b1, a1) in zip(w, w[1:]):
            n[0 if a1 - a0 == b0 - b1 else 1 if a1 - a0 == b1 - b0 else 2] += 1
        got = ("mirrored", "forward", "other")[n.index(max(n))] if sum(n) >= 8 else "none"
        if got != "none" or len(log) < cap:
            break
    KNOWN[cell] = got
    return got

def second():
    """The engine's census against `net_of`, on whole snapshots."""
    from collections import Counter
    for d, e in ((OUT / "A" / RUNS[0], 50000), (OUT / "A" / RUNS[1], 40000), (OUT / "H_off" / RUNS[3], 33000), (OUT / "H_on" / RUNS[1], 31000)):
        c = Counter(net_of(c) for c in cells_of(d / f"snap_{e:07}.bin") if any(c))
        r = next(r for r in rows(d) if int(r["epoch"]) == e)
        print(d, e, dict(c), "agrees:", all(c[k] == int(r[f"net_{k}"]) for k in ("mirrored", "forward", "other", "none")), flush=True)

def hidden():
    """What the 100-epoch rows of arm A could have missed: forward copiers that come and go (every epoch of the first 600), and programs with
    no arrangement that persist, that is copy in a way the law cannot see (at least 4 cells, and already there 1,000 epochs before)."""
    dirs = [OUT / "hidden" / n for n in RUNS]
    if not (dirs[0] / "final.bin").exists():
        for i in (0, 2):
            wait([run(OUT / "A" / f"start_{k}.bin", dirs[k], "--epochs", 30600, "--set", "output.metrics_every=1") for k in (i, i + 1)])
    for d, n in zip(dirs, RUNS):
        f = [int(r["net_forward"]) for r in rows(d)]
        print(f"{n}: forward cells in {sum(x > 0 for x in f)} of {len(f)} epochs, at most {max(f)}")
    for arm in ("none", "A"):
        for n in RUNS:
            seen = kept = 0
            prev = set()
            for p in sorted((OUT / arm / n).glob("snap_*.bin")):
                none = {md.canon("".join(c for c in q["program"] if c in md.OPS)): int(q["count"]) for q in profile(p, 200) if q["net"] == ""}
                big = {k for k, v in none.items() if v >= 4}
                seen, kept, prev = seen + len(big), kept + len(big & prev), set(none)
            print(f"{arm} {n}: programs with no arrangement and >= 4 cells {seen}, already there 1,000 epochs earlier {kept}", flush=True)

def resist():
    """40 hand-made forward copiers again, now into worlds at 50,000: arm A (never met one) and H_on (lived with them), disease on, 16 forks."""
    for arm in ("A", "H_on"):
        for k, n in enumerate(RUNS):
            p = OUT / arm / n / "final.bin"
            had = int(rows(OUT / arm / n)[-1]["net_forward"])
            got = counted(f"resist_{arm}_{k}", p, FORWARD["short"], 40, "net_forward")
            print(f"{arm} {n}: forward cells already there {had}; after adding 40, at t = 0, 20, 50: {' '.join(f'{x:.0f}' for x in got)}", flush=True)

LOOP = __import__("re").compile(rb"\[[^][<>{}+.,-]*\{[^][<>{}+.,-]*\.[^][<>{}+.,-]*>")  # `[{.>`, with any data in between

def loop_at(path):
    """The first copy loop `[{.>` of every cell that has one: its median place (byte 0-63), and the share of cells where it starts at byte 12 or later."""
    at = [m.start() for m in map(LOOP.search, cells_of(path)) if m]
    return f"{median(at):.0f} ({sum(a >= 12 for a in at) / len(at):.0%})"

def loops(cell):
    """The bytes of the copy loops of a mirrored copier: `[{.>]` and its mirror image `]>.{[`."""
    at = [i for i in range(64) if chr(cell[i]) in "<>{}-+.,[]"]
    t = "".join(chr(cell[i]) for i in at)
    return {at[j + x] for w in ("[{.>]", "]>.{[") for j in range(len(t)) if t.startswith(w, j) for x in range(5)}

def runs_on(src):
    """Does the only program of `src` copy itself for two generations, mirrored, and never halt within its 8,192 steps?"""
    q, = profile(src, 1)
    return (q["solo_first"], q["solo_second"], q["cost_first"], q["net"]) == ("1", "1", "8192", "mirrored")

def shield():
    """In H_on the evolved copiers move their loop from the edge of the cell to its middle. Is that an answer to the forward copier?
    1. Where is the loop in every arm. 2. The dominant of epoch 30,000 as it was, and with the same instructions packed into the middle of
    the cell, 40 copies of each put into worlds with forward copiers (40 epochs after they were handed over) and without; disease on.
    "nohalt" is the control for the packed version no longer halting: loop at the edge, spacing kept."""
    for arm in ("none", "A", "C", "H_on"):
        for n in RUNS:
            print(arm, n, "loop at byte, median (share at 12 or later):", {e: loop_at(p) for e in (31000, 32000, 34000, 36000, 40000, 45000, 50000) if (p := OUT / arm / n / f"snap_{e:07}.bin").exists()}, flush=True)
    f = lambda w: "  ".join(f"t={t} {m:+.2f} ({s:.2f})" for t, (m, s) in w.items())
    for k in range(4):
        hand = OLD / "invade" / f"hand_{k}.bin"
        edge = cells_of(hand)[0]
        core = md.ops(edge).encode()
        middle = b" " * ((64 - len(core)) // 2) + core + b" " * (64 - len(core) - (64 - len(core)) // 2)
        # the packed version also stops halting, so a third: the edge version, its spacing kept, with the fewest instructions blanked that stop the halting
        inner = [i for i in range(64) if chr(edge[i]) in "<>{}-+.,[]" and i not in loops(edge)]
        blanked = (bytes(32 if i in cut else b for i, b in enumerate(edge)) for n in range(1, len(inner) + 1) for cut in combinations(inner, n))
        nohalt = next(c for c in blanked if runs_on(only(hand, OUT / "shield" / f"nohalt_{k}.bin", c)))
        rival = OUT / "shield" / f"rival_{k}"
        if not (rival / "final.bin").exists():
            wait([run(OUT / "H_on" / f"start_{k}.bin", rival, "--epochs", 30140)])
        for tag, present in (("with forward copiers", rival / "final.bin"), ("without", OUT / "check" / f"crash_{k}" / "final.bin")):
            for name, code in (("edge", edge), ("middle", middle)) + ((("nohalt", nohalt),) if tag != "without" else ()):
                src = only(hand, OUT / "shield" / f"{name}_{k}.bin", code)
                q, = profile(src, 1)
                w, = fitness(f"shield_{name}_{tag.split()[-1]}_{k}", present, src, 40)
                print(f"seed {k} {tag:21} loop at the {name:6} (alone: {q['solo_first']}{q['solo_second']}, {q['cost_first']} steps, {q['net']})  w {f(w)}", flush=True)

def assay():
    """Winners at 50,000 with and without the disease behind them, each put into the other's population, disease off (as in experiment 11)."""
    for k, n in enumerate(RUNS):
        old, new = OUT / "none" / n / "final.bin", sick(OUT / "A" / n / "final.bin", OUT / "invade" / f"new_{k}.bin", None)
        a = {t: mean(w[20][0] for w in fitness(f"{t}_{k}", p, s_, 400, 3, (20,)))
             for t, p, s_ in (("new_into_old", old, new), ("old_into_old", old, old), ("old_into_new", new, old), ("new_into_new", new, new))}
        print(n, "disease off:", "  ".join(f"{t} {x:+.2f}" for t, x in a.items()), f"  A_d {(a['new_into_old'] - a['old_into_old']) - (a['old_into_new'] - a['new_into_new']):+.2f}", flush=True)

def handed():
    """40 copies of the hand-made forward copier `short`, put in at random: `on` into the worlds the new disease has crashed (epoch 30,100, to 50,000),
    `off` into the healthy worlds of epoch 30,000 with no disease (to 33,000)."""
    on = sys.argv[3] == "on"
    arm, end, args = ("H_on", 50000, ()) if on else ("H_off", 33000, ("--set", "output.metrics_every=10", "--set", "output.snapshot_every=100"))
    src = [OUT / "check" / f"crash_{k}" / "final.bin" if on else sick(LD / n / "snap_0030000.bin", OUT / arm / f"clean_{k}.bin", None, end) for k, n in enumerate(RUNS)]
    wait([run(planted(p, OUT / arm / f"start_{k}.bin", FORWARD["short"], 40), OUT / arm / RUNS[k], "--epochs", end, *args) for k, p in enumerate(src)])
    for n in RUNS:
        r = rows(OUT / arm / n)
        print(arm, n, "live, forward cells:", {x["epoch"]: (int(x["live"]), int(x["net_forward"])) for x in r if int(x["epoch"]) in (30000, 30020, 30050, 30100, 30200, 30500, 31000, 33000, 40000, 50000)}, flush=True)
        print("    ", say(OUT / arm / n, end - 1000, end))

def report():
    sys.argv[3:] = sys.argv[3:] or ["none", "A", "C"]
    md.report()
    for arm in sys.argv[3:]:
        for n in RUNS:
            print(f"{arm:4} {n} {say(OUT / arm / n, 31000, 50000)}")

if __name__ == "__main__":
    {"gate": gate, "same": same, "check": check, "screen": screen, "arms": arms, "off": off, "handed": handed, "near": near, "second": second, "hidden": hidden, "resist": resist, "shield": shield, "assay": assay, "report": report}[sys.argv[2]]()
