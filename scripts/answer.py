# /// script
# dependencies = ["pillow", "numpy"]
# ///
"""Experiment 13 (RESEARCH.md): does the defence of experiment 12 repeat in new worlds, and does the rival answer it?

usage: uv run scripts/answer.py BIN worlds | arms | test1 | test2 | rivals | halves | futures | doubled       (in this order; about 1.5 hours on 8 cores)
       uv run scripts/answer.py BIN pilot | saved       (these two read experiment 12's runs)
BIN is a build of this repo, copied out of target/ so that a rebuild cannot change it. Here it is the binary named in runs/net/BIN.

Everything is written under runs/answer/. The criteria are in runs/answer/CRITERION.md, written before the first run.
Reuses scripts/method_disease.py and scripts/net_disease.py (experiments 11 and 12).
"""
import random, re, subprocess, sys, time
from collections import Counter
from math import log, sqrt
from pathlib import Path
from statistics import mean, median, stdev

import method_disease as md
import net_disease as nd
from method_disease import BIN, cells_of, ops, profile, rows, run, wait
from net_disease import FORWARD, LOOP, net_of, rows_epoch, write_cells

FROZEN = Path("runs/net/BIN")
assert not FROZEN.exists() or BIN == FROZEN.read_text().strip(), "use the frozen binary named in runs/net/BIN"  # a fresh clone has none
OUT = Path("runs/answer")
WORLDS = [f"run_{r:04}" for r in range(8)]
md.OUT = nd.OUT = OUT  # their helpers write there and loop over these
md.RUNS = nd.RUNS = WORLDS
SHORT, LANES = FORWARD["short"], 8

def batches(jobs):
    """Run (snapshot, out, *args) jobs, LANES at a time; a job whose final.bin exists is not run again."""
    todo = [j for j in jobs if not (j[1] / "final.bin").exists()]
    for i in range(0, len(todo), LANES):
        wait([run(*j) for j in todo[i:i + LANES]])

def worlds():
    """universes/answer.toml: long_death with starvation on and new seeds, 0 to 30,100, the net disease from 30,000."""
    assert not (OUT / "worlds").exists(), "already run"
    subprocess.run([BIN, "sweep", "universes/answer.toml", "--out", OUT / "worlds", "--threads", str(LANES)], check=True)
    new = [r["seed"] for r in rows(OUT / "worlds", "summary.csv")]
    if (old := Path("runs/long_death/summary.csv")).exists():
        assert not {r["seed"] for r in rows(old.parent, old.name)} & set(new), "seeds reused"
    assert len(set(new)) == 8
    print("seeds", new)

def start(arm, k):
    """The snapshot arm R, N or S starts from: world k at 30,100, with 40 rivals, untouched, or with rivals only."""
    src, dst = OUT / "worlds" / WORLDS[k] / "final.bin", OUT / arm / f"start_{k}.bin"
    assert rows_epoch(src) == 30100
    if arm == "R":
        return nd.planted(src, dst, SHORT, 40)
    return write_cells(src, dst, [SHORT if arm == "S" and any(c) else c for c in cells_of(src)])

def arms():
    for arm in "RNS":
        t = time.time()
        batches([(start(arm, k), OUT / arm / n, "--epochs", 50000) for k, n in enumerate(WORLDS)])
        print(f"{arm}: {time.time() - t:.0f} s", flush=True)

def pilot():
    """Timing, and does a world of rivals only live? The old crashed worlds, 1,000 epochs."""
    jobs = []
    for k in range(4):
        src = Path(f"runs/net/check/crash_{k}/final.bin")
        for tag, cells in (("only", [SHORT if any(c) else c for c in cells_of(src)]), ("as_is", cells_of(src))):
            jobs.append((write_cells(src, OUT / "pilot" / f"{tag}_{k}.bin", cells), OUT / "pilot" / f"{tag}_{k}", "--epochs", 31100))
    t = time.time()
    batches(jobs)
    print(f"8 side by side: {(time.time() - t):.1f} ms per epoch")
    for _, d, *_ in jobs:
        print(d.name, [(int(r["epoch"]), int(r["live"]), int(r["net_forward"])) for r in rows(d)[::2]])

ANY = re.compile(rb"\[[^][]*[.,][^][]*\]")  # the first innermost loop that copies

def kinds(path):
    """The non-empty cells of a snapshot by arrangement."""
    out = {"mirrored": [], "forward": [], "other": [], "none": []}
    for c in cells_of(path):
        if any(c):
            out[net_of(c)].append(c)
    return out

def anatomy(cell):
    """What `cell` does alone next to an empty partner."""
    from day4_clips import collide
    tape = collide(cell, bytes(64), 8192)
    w = [((h0, h1) if op == "." else (h1, h0), i) for i, (_, _, h0, h1, op, _) in enumerate(tape) if op in ".,"]
    into = [(a, b - 64, i) for (a, b), i in w if a < 64 <= b]
    places = list(dict.fromkeys(b for _, b, _ in into))
    child = tape[-1][5][64:]
    m = ANY.search(cell)
    return {"program": ops(cell), "loop": m.start() if m else None, "writes": len(into), "bytes": len(places), "first": places[0] if places else None, "last": places[-1] if places else None,
            "up": sum(b > a for a, b in zip(places, places[1:])) / max(len(places) - 1, 1), "wait": into[0][2] if into else None, "steps": len(tape), "halts": len(tape) < 8192,
            "exact": child == cell, "same": ops(child) == ops(cell), "walk": b"[}}}}}}}}-]" in cell}

def _saved(job):
    k, e = job
    path = Path(f"runs/net/H_on/run_000{k}") / ("snap_%07d.bin" % e)
    kind = kinds(path)
    return k, e, {n: len(v) for n, v in kind.items()}, [anatomy(c) for c in kind["forward"]]

def table(name, results):
    """One line per snapshot about its forward cells."""
    med = lambda v: f"{median(v):.0f}" if v else "-"
    for tag, e, n, a in results:
        if not a:
            print(f"{name} {tag} {e}: no forward cells"); continue
        g = lambda k: [x[k] for x in a if x[k] is not None]
        share = lambda k: sum(bool(x[k]) for x in a) / len(a)
        print(f"{name} {tag} {e}: {len(a):4} forward  walk kept {share('walk'):.0%}  loop at {med(g('loop'))}  first/last byte written {med(g('first'))}/{med(g('last'))}  bytes {med(g('bytes'))}  upward {mean(g('up')):.0%}  "
              f"steps to first write {med(g('wait'))}  steps {med(g('steps'))}  halts {share('halts'):.0%}  same program in child {share('same'):.0%}  instructions {med([len(x['program']) for x in a])}", flush=True)
        for p, c in Counter(x["program"] for x in a).most_common(2):
            print(f"      {c:4}  {p}")

def saved():
    """Step 1, exploratory: the forward copiers of experiment 12's H_on, worlds 0 and 3."""
    table("H_on world", pool(_saved, [(k, e) for k in (0, 3) for e in (*range(31000, 35000, 1000), *range(36000, 50001, 2000))]))

def at(arm, k, e):
    """The snapshot of an arm at epoch e."""
    return OUT / arm / WORLDS[k] / f"snap_{e:07}.bin"

def _loops(job):
    """The numbers of test 1 for one snapshot: `loop_at`'s median, over how many cells, the share of mirrored cells it matches, and the fallback's median."""
    arm, k, e = job
    m = [x.start() for x in map(LOOP.search, cells_of(at(arm, k, e))) if x]
    mirrored = kinds(at(arm, k, e))["mirrored"]
    f = [x.start() for x in map(ANY.search, mirrored) if x]
    return job, (median(m) if m else None, len(m), sum(bool(LOOP.search(c)) for c in mirrored) / max(len(mirrored), 1), median(f) if f else None, len(mirrored))

def pool(f, jobs):
    from multiprocessing import Pool
    with Pool(min(LANES, 3)) as p:  # beside a batch of runs this stays within 11 cores
        return p.map(f, jobs, chunksize=1)

def test1():
    """Criterion: runs/answer/CRITERION.md. R's median loop byte against N's at 36,000."""
    got = dict(pool(_loops, [(a, k, e) for e in (36000, 31000, 40000, 45000, 50000) for a in "RN" for k in range(8)]))
    passed, held = [], []
    for k in range(8):
        (r, n_r, cov_r, any_r, _), (n, n_n, cov_n, any_n, _) = got["R", k, 36000], got["N", k, 36000]
        fallback = min(cov_r, cov_n) < 0.5
        a, b = (any_r, any_n) if fallback else (r, n)
        ok = a is not None and b is not None and n_r >= 40 and a - b >= 8
        passed.append(ok); held.append(forward_at("R", k, 30200) >= 400)
        print(f"world {k}: R {r} ({n_r} cells, {cov_r:.0%} of mirrored)  N {n} ({n_n} cells, {cov_n:.0%})  fallback R {any_r} N {any_n}{' DECIDES' if fallback else ''}  {'pass' if ok else 'fail'}   "
              f"rival at 30,200: {forward_at('R', k, 30200)} {'took hold' if held[-1] else 'did not'}", flush=True)
        print("        over time, R / N:", "  ".join(f"{e}: {got['R', k, e][0]} / {got['N', k, e][0]}" for e in (31000, 36000, 40000, 45000, 50000)))
        print("        forward cells in R:", {e: forward_at("R", k, e) for e in (30200, 31000, 33000, 36000, 40000, 45000, 50000)}, " in S:", {e: forward_at("S", k, e) for e in (31000, 36000, 50000)})
    print(f"Test 1: {sum(passed)} of 8 worlds; where the rival took hold {sum(p and h for p, h in zip(passed, held))} of {sum(held)}. {'PASS' if sum(passed) >= 7 else 'FAIL'}")

def forward_at(arm, k, e, kind="forward"):
    return next(int(r[f"net_{kind}"]) for r in rows(OUT / arm / WORLDS[k]) if int(r["epoch"]) == e)

def _rivals(job):
    k, arm = job
    e = meet_at(k)
    f = kinds(at(arm, k, e))["forward"]
    return f"{arm} world {k}", e, None, [anatomy(c) for c in random.Random(0).sample(f, min(len(f), 200))]

def rivals():
    """What the rivals of test 2 look like (up to 200 forward cells each). Not deciding."""
    table("rivals", [("original", 0, None, [anatomy(SHORT)])] + pool(_rivals, [(k, a) for k in range(8) for a in "RS"]))

def _halves(job):
    arm, k, e = job
    f = kinds(at(arm, k, e))["forward"]
    return job, (len(f), sum(ops(c[:32]) == ops(c[32:]) != "" for c in f), sum("[}}}}}}}}-]" in ops(c) for c in f))

def halves():
    """Seen in `rivals`, after the fact: rivals that live alone end up as the same 32-byte program twice per cell. How many, and when? Forward cells, share doubled, share that keep the original walk of 8."""
    es = (31000, 32000, 34000, 37000, 40000, 45000, 50000)
    got = dict(pool(_halves, [(a, k, e) for a in "RS" for k in range(8) for e in es]))
    for a in "RS":
        for k in range(8):
            print(f"{a} world {k}:", "  ".join(f"{e // 1000}k: {n} {d / max(n, 1):.0%} {w / max(n, 1):.0%}" for e in es for n, d, w in [got[a, k, e]]), flush=True)

is_doubled = lambda c: ops(c[:32]) == ops(c[32:]) != ""

def doubled():
    """The program rivals become when they live alone, put in by hand: against residents, and among rivals."""
    jobs, code = [], {}
    for k in range(8):
        top = Counter(c for c in kinds(at("S", k, 50000))["forward"] if is_doubled(c) and twice(c)).most_common(1)
        if top:
            code[k] = top[0][0]
    for k, c in code.items():
        for name, cell in (("doubled", c), ("original", SHORT)):
            for where, src, to in (("residents", OUT / "worlds" / WORLDS[k] / "final.bin", 50), ("rivals", OUT / "S" / f"start_{k}.bin", 100)):
                if (name, where) == ("original", "rivals"):
                    continue  # nothing to see: the world is already made of it
                d = OUT / "doubled" / f"{k}_{where}_{name}"
                jobs += [(nd.planted(src, d / f"{f}.bin", cell, 40, seed=f), d / f"{f}", "--fork", f, "--epochs", 30100 + to, "--set", "output.metrics_every=10", "--set", "output.snapshot_every=0") for f in range(16)]
    batches(jobs)
    lost = spread = 0
    ms = lambda v: (mean(v), stdev(v) / 4)
    for k, c in code.items():
        end = lambda name: [int(rows(OUT / "doubled" / f"{k}_residents_{name}" / f"{f}")[-1]["net_forward"]) for f in range(16)]
        a, b = end("doubled"), end("original")
        n = [sum(map(is_doubled, cells_of(OUT / "doubled" / f"{k}_rivals_doubled" / f"{f}" / "final.bin"))) for f in range(16)]
        (d, sd), (m, sm) = ms([x - y for x, y in zip(a, b)]), ms([x - 40 for x in n])
        lost += d < -2 * sd; spread += m > 2 * sm
        print(f"world {k}: {ops(c)}  against residents at t = 50: {mean(a):.0f} forward cells, original {mean(b):.0f}, difference {d:+.0f} ({sd:.0f});  among rivals, doubled cells at t = 100: {mean(n):.0f} ({sm:.0f}) from 40", flush=True)
    print(f"worse than the original against residents in {lost} of {len(code)}, spreads among rivals in {spread} of {len(code)}")

def _look(path):
    """(mirrored cells, forward cells, median loop byte of the mirrored ones, how many of them have a loop, share of forward cells doubled)"""
    c = kinds(path)
    m = [x.start() for x in map(LOOP.search, c["mirrored"]) if x]
    return len(c["mirrored"]), len(c["forward"]), median(m) if m else None, len(m), sum(map(is_doubled, c["forward"])) / max(len(c["forward"]), 1)

def futures():
    """Trying to break "move the copy loop or die": every R world twice more, with other random futures. And the predictions about doubled rivals."""
    batches([(OUT / "R" / f"start_{k}.bin", OUT / "R2" / f"{n}_{f}", "--fork", f, "--epochs", 50000) for f in (101, 102) for k, n in enumerate(WORLDS)])
    dirs = {(k, f): OUT / "R" / n if f == "first" else OUT / "R2" / f"{n}_{f}" for k, n in enumerate(WORLDS) for f in ("first", 101, 102)}
    es = range(31000, 50001, 1000)
    jobs = [(k, f, e) for k, f in dirs for e in es]
    got = dict(zip(jobs, pool(_look, [dirs[k, f] / f"snap_{e:07}.bin" for k, f, e in jobs])))
    _n = {(k, e): v[0] for (_, k, e), v in pool(_loops, [("N", k, e) for k in range(8) for e in es])}
    away = {(k, e): _n[k, e] for k in range(8) for e in (36000, 50000)}
    state = lambda k, f, e: "wiped out" if got[k, f, e][0] < 40 else "defended" if got[k, f, e][3] and got[k, f, e][2] - away[k, e] >= 8 else "neither"
    tally, a, late = Counter(), [], []
    for k, f in dirs:
        x = [got[k, f, e] for e in es]
        new = "first" if f == "first" else "again"
        alive = [e for e, v in zip(es, x) if v[0] >= 40]
        gone = alive[-1] + 1000 if alive[-1] < 50000 else None
        most = max(v[4] for v in x if v[0] >= 40)
        for e in (36000, 50000):
            tally[new, e, state(k, f, e)] += 1
        if new == "again":
            a.append(most <= 0.5)
            if gone and gone <= 42000:
                late.append(x[-1][4] > 0.5)
        ns = {e: _n[k, e] for e in es}
        step = max((v[2] - ns[e], e) for e, v in zip(es, x) if v[0] >= 40 and v[3])
        print(f"world {k} {f}: at 36,000 {state(k, f, 36000)}, at 50,000 {state(k, f, 50000)}: {x[-1][0]} mirrored, {x[-1][1]} forward, loop {x[-1][2]} (N {away[k, 50000]});  residents gone from {gone}; furthest in beyond N {step[0]:+.0f} (at {step[1]:,}); "
              f"rivals doubled: at most {most:.0%} while residents live, {x[-1][4]:.0%} at 50,000", flush=True)
    print(dict(tally))
    print(f"new runs: (a) held in {sum(a)} of {len(a)}; (b) doubled at 50,000 in {sum(late)} of {len(late)} runs whose residents were gone by 42,000")

def meet_at(k):
    """The epoch of world k's cross: 50,000, or the last snapshot of R with at least 40 cells of both kinds; None if S has too few there."""
    e = next((e for e in range(50000, 30999, -1000) if min(forward_at("R", k, e), forward_at("R", k, e, "mirrored")) >= 40), None)
    return e if e and forward_at("S", k, e) >= 40 else None

def twice(cell):
    """Does it copy itself alone for two generations?"""
    from day4_clips import collide
    child = collide(cell, bytes(64), 8192)[-1][5][64:]
    return ops(child) == ops(cell) and ops(collide(child, bytes(64), 8192)[-1][5][64:]) == ops(cell)

def _prepare(k):
    """Every start snapshot of world k's crosses."""
    e = meet_at(k)
    if e is None:
        return k, None, None
    late, s_kinds = kinds(at("R", k, e)), kinds(at("S", k, e))
    rng = random.Random(1000 + k)
    snaps = {"early": OUT / "worlds" / WORLDS[k] / "final.bin", "late": OUT / "cross" / f"late_{k}.bin"}
    is_forward = set(late["forward"])
    write_cells(at("R", k, e), snaps["late"], [rng.choice(late["mirrored"]) if c in is_forward else c for c in cells_of(at("R", k, e))])
    rivals = {"original": [SHORT] * 40, "R": late["forward"], "S": s_kinds["forward"]}
    for where, snap in snaps.items():
        base = cells_of(snap)
        full = [i for i, c in enumerate(base) if any(c)]
        for f in range(16):
            spots = random.Random(f"{k} {where} {f}").sample(full, 40)
            for name, cells in rivals.items():
                new = base[:]
                for i, c in zip(spots, random.Random(f"{k} {name} {f}").sample(cells, 40)):
                    new[i] = c
                write_cells(snap, OUT / "cross" / f"{k}_{where}_{name}" / f"{f}.bin", new)
    good = {n: mean(twice(c) for c in random.Random(0).sample(v, 40)) for n, v in rivals.items()}
    return k, e, good

def test2():
    """Criterion: runs/answer/CRITERION.md. The crosses, then the verdict."""
    ready = pool(_prepare, range(8))
    jobs = [(k, e, where, name, f) for k, e, _ in ready if e for where in ("early", "late") for name in ("original", "R", "S") for f in range(16)]
    batches([(OUT / "cross" / f"{k}_{w}_{n}" / f"{f}.bin", OUT / "cross" / f"{k}_{w}_{n}" / f"{f}", "--fork", f, "--epochs", (30100 if w == "early" else e) + 50, "--set", "output.metrics_every=5", "--set", "output.snapshot_every=0")
             for k, e, w, n, f in jobs])
    x = {}
    for k, e, w, n, f in jobs:
        r = rows(OUT / "cross" / f"{k}_{w}_{n}" / f"{f}")
        x[k, w, n, f] = {int(q["epoch"]) - int(r[0]["epoch"]): int(q["net_forward"]) for q in r}
        assert x[k, w, n, f][0] == 40 and max(x[k, w, n, f]) == 50, (k, w, n, f, x[k, w, n, f])
    ms = lambda v: (mean(v), stdev(v) / 4)
    show = lambda v: "{:+.2f} ({:.2f})".format(*v)
    passed, strict, testable = [], [], []
    for k, e, good in ready:
        if not e:
            print(f"world {k}: not testable: forward cells at 50,000 R {forward_at('R', k, 50000)} S {forward_at('S', k, 50000)}"); continue
        testable.append(k)
        col = lambda w, n, t: [x[k, w, n, f][t] for f in range(16)]
        beats = lambda w, a, b, t: ms([p - q for p, q in zip(col(w, a, t), col(w, b, t))])
        gain = lambda w, a, t: ms([log((p + 1) / (q + 1)) for p, q in zip(col(w, a, t), col(w, "original", t))])
        def more(a, t):
            (l, sl), (r, sr) = gain("late", a, t), gain("early", a, t)
            return l - r, sqrt(sl * sl + sr * sr)
        print(f"world {k}, rivals of {e}; copy themselves twice alone:", {n: f"{g:.0%}" for n, g in good.items()})
        for w in ("early", "late"):
            print(f"   {w:5} residents, mean forward cells at t = 0, 10, 20, 50:", "   ".join(f"{n} " + " ".join(f"{mean(col(w, n, t)):.0f}" for t in (0, 10, 20, 50)) for n in ("original", "R", "S")))
        a, b, c, c10 = beats("late", "R", "original", 50), beats("late", "R", "S", 50), more("R", 50), more("R", 10)
        ok = [m > 2 * s for m, s in (a, b, c, c10)]
        print(f"   late, t = 50: R - original {show(a)}  R - S {show(b)}  gain late - early {show(c)}; at t = 10 {show(c10)}   {['no', 'yes'][ok[0]]} {['no', 'yes'][ok[1]]} {['no', 'yes'][ok[2]]} ({['no', 'yes'][ok[3]]})  {'pass' if all(ok[:3]) else 'fail'}")
        print(f"   not deciding: t = 20: R - original {show(beats('late', 'R', 'original', 20))}  R - S {show(beats('late', 'R', 'S', 20))}  gain late - early {show(more('R', 20))};  "
              f"early, t = 50: R - original {show(beats('early', 'R', 'original', 50))}  S - original {show(beats('early', 'S', 'original', 50))};  S gain late - early {show(more('S', 50))}", flush=True)
        passed += [k] * all(ok[:3]); strict += [k] * all(ok)
    at_end = [k for k, e, _ in ready if e == 50000]
    enough = lambda p, n: "not settled" if len(n) < 4 else "PASS" if len(p) >= 4 and len(p) >= 0.75 * len(n) else "FAIL"
    print(f"Test 2: {len(passed)} of {len(testable)} testable worlds: {enough(passed, testable)}; of those tested at 50,000, {len(set(passed) & set(at_end))} of {len(at_end)}. With the t = 10 check {len(strict)} of {len(testable)}: {enough(strict, testable)}")

if __name__ == "__main__":
    {"worlds": worlds, "pilot": pilot, "arms": arms, "saved": saved, "test1": test1, "test2": test2, "futures": futures, "rivals": rivals, "halves": halves, "doubled": doubled}[sys.argv[2]]()
