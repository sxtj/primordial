#!/usr/bin/env python3
"""Experiment 11 (RESEARCH.md): a disease that matches how programs copy. Stdlib only.

usage: scripts/method_disease.py BIN gate1 | screen | arms | report [ARM...] | assay
       uv run --with pillow --with numpy python scripts/method_disease.py BIN check | parasites

Every run continues a runs/long_death snapshot of epoch 30,000 whose stored config has a [disease] law added. That gives
the same history as running the law from epoch 0 (checked by state hash in experiments 10 and 11) and saves simulating the first 30,000 of 50,000 epochs.
"""
import csv, re, struct, subprocess, sys
from collections import Counter
from pathlib import Path

BIN, LD, OUT = sys.argv[1], Path("runs/long_death"), Path("runs/method")
RUNS = [f"run_{r:04}" for r in range(4)]

def sick(src, dst, law, epochs=50000):
    """Copy snapshot `src` to `dst` with its [disease] table replaced by `law` (a dict; None removes it)."""
    d = src.read_bytes()
    n, = struct.unpack_from("<Q", d, 8)
    cfg = re.sub(r"\[disease\]\n(?:[^\[\n].*\n)*\n?", "", d[16:16 + n].decode())
    cfg = re.sub(r"^epochs = \d+", f"epochs = {epochs}", cfg, flags=re.M)
    if law:
        cfg += "\n[disease]\n" + "".join(f"{k} = {v}\n" for k, v in law.items())
    cfg = cfg.encode()
    dst.parent.mkdir(parents=True, exist_ok=True)
    dst.write_bytes(d[:8] + struct.pack("<Q", len(cfg)) + cfg + d[16 + n:])
    return dst

def run(snap, out, *args):
    """Start a run in the background, one thread each (4 run side by side)."""
    out.mkdir(parents=True, exist_ok=True)
    return subprocess.Popen([BIN, "run", snap, "--threads", "1", "--out", out, *map(str, args)], stderr=open(out / "log.txt", "w"))

def wait(procs):
    for p in procs:
        assert p.wait() == 0, p.args

def rows(d, name="metrics.csv"):
    return list(csv.DictReader(open(d / name)))

def census(d, epoch):
    return {r["method"]: int(r["count"]) for r in rows(d, "methods.csv") if int(r["epoch"]) == epoch}

def gate1():
    """Method census of old runs, first-epoch kill share at rate 1, and the cost of measuring (rate 0)."""
    import time
    jobs = []
    for k, name in enumerate(RUNS):
        base = LD / name / "snap_0030000.bin"
        jobs.append(run(base, OUT / "gate1" / f"none_{k}", "--epochs", 30000))
        jobs.append(run(Path("runs/disease_same") / name / "snap_0050000.bin", OUT / "gate1" / f"same_{k}", "--epochs", 50000))
        snap = sick(base, OUT / "gate1" / f"first_{k}.bin", {"rate": 1.0, "start": 30000, "target": '"method"'})
        jobs.append(run(snap, OUT / "gate1" / f"first_{k}", "--epochs", 30001, "--set", "output.metrics_every=1"))
    wait(jobs)
    for tag, epoch in (("none", 30000), ("same", 50000)):
        for k in range(4):
            r, c = rows(OUT / "gate1" / f"{tag}_{k}")[-1], census(OUT / "gate1" / f"{tag}_{k}", epoch)
            occ, top = int(r["occupied"]), max(c, key=c.get)
            print(f"{tag} run {k} epoch {epoch}: occupied {occ}, top method {top} {c[top] / occ:.1%}, no method {float(r['no_method_share']):.1%}, others {sorted(c.items(), key=lambda x: -x[1])[1:4]}, programs {r['genotypes']}")
    for k in range(4):
        a, b = rows(OUT / "gate1" / f"first_{k}")
        print(f"run {k}: first epoch kills {b['disease_deaths']} of {a['occupied']} occupied = {int(b['disease_deaths']) / int(a['occupied']):.1%}")
    for law in (None, {"rate": 0.0, "start": 30000, "target": '"method"'}):
        snaps = [sick(LD / n / "snap_0030000.bin", OUT / "gate1" / f"time_{k}.bin", law) for k, n in enumerate(RUNS)]
        t = time.time()
        wait([run(s, OUT / "gate1" / f"time_{k}", "--epochs", 30500) for k, s in enumerate(snaps)])
        ms = (time.time() - t) / 500 * 1000
        h = [rows(OUT / "gate1" / f"time_{k}")[-1]["hash"] for k in range(4)]
        print(f"{'no disease' if not law else 'measured at rate 0'}: {ms:.1f} ms per epoch, 4 runs side by side, hashes at 30,500 {h}")

RATES = (1.0, 0.5, 0.25, 0.1)

def survived(d, span=500):
    """Set before the screen ran: live cells in every row of the last `span` epochs. With death 0.2 nothing outlives a few dozen epochs without copying."""
    r = rows(d)
    end = int(r[-1]["epoch"])
    return all(int(x["live"]) > 0 for x in r if int(x["epoch"]) > end - span)

def describe(d, span=1000):
    """One line per run: survival, then means over the last `span` epochs."""
    from statistics import mean
    r = rows(d)
    end = int(r[-1]["epoch"])
    last = [x for x in r if int(x["epoch"]) > end - span]
    occ = {int(x["epoch"]): int(x["occupied"]) for x in last}
    tot, slow = Counter(), Counter()
    for x in rows(d, "methods.csv"):
        if int(x["epoch"]) in occ:
            tot[x["method"]] += int(x["count"]); slow[x["method"]] += int(x["slow"])
    n = max(sum(occ.values()), 1)
    low = min(r, key=lambda x: int(x["live"]))
    m = lambda k: mean(float(x[k]) for x in last)
    top = "  ".join(f"{k} {v / n:.1%}" for k, v in tot.most_common(4))
    return (f"{'survived' if survived(d) else 'EXTINCT '} live {m('live'):6.0f} (low {low['live']} at {low['epoch']})  occupied {m('occupied'):6.0f}  disease deaths {m('disease_deaths'):6.1f}  "
            f"no method {m('no_method_share'):.1%} (slow {sum(slow.values()) / n:.1%})  eff. programs {m('eff_genotypes'):.0f}  fidelity {m('faithful') / max(m('copies'), 1):.2f}  methods: {top}")

def screen():
    for rate in RATES:
        for k, n in enumerate(RUNS):
            sick(LD / n / "snap_0030000.bin", OUT / "screen" / f"r{rate}_{k}.bin", {"rate": rate, "start": 30000, "target": '"method"'})
    for group in (RATES[:2], RATES[2:]):  # 8 runs side by side
        wait([run(OUT / "screen" / f"r{rate}_{k}.bin", OUT / "screen" / f"r{rate}_{k}", "--epochs", 33000, "--set", "output.metrics_every=20", "--set", "output.snapshot_every=500")
              for rate in group for k in range(4)])
    for rate in RATES:
        for k in range(4):
            print(f"rate {rate} run {k}: {describe(OUT / 'screen' / f'r{rate}_{k}')}")

def arms():
    """Full runs, epochs 30,000 to 50,000. none: the long_death runs replayed for the new columns. B continues A at 40,000,
    which is the same history as running B's law from the start."""
    from statistics import mean
    law = lambda target, rate=1.0, start=30000, **kw: {"rate": rate, "start": start, "target": f'"{target}"', **kw}
    snap = lambda arm, k, law, base=None: sick(base or LD / RUNS[k] / "snap_0030000.bin", OUT / arm / f"start_{k}.bin", law)
    go = lambda arm, laws, *args: [run(snap(arm, k, w), OUT / arm / RUNS[k], *args) for k, w in enumerate(laws)]
    deaths = lambda arm, lo, hi: [mean(int(x["disease_deaths"]) for x in rows(OUT / arm / n) if lo < int(x["epoch"]) <= hi) for n in RUNS]
    fine = ("--set", "output.metrics_every=1")
    # D: every random pair dies in the first epoch at rate 1; scale that to the share the method disease kills
    wait(go("cal_all", [law("random", end=30001)] * 4, "--epochs", 30001, *fine))
    wait(go("cal_first", [law("method")] * 4, "--epochs", 30001, *fine))
    d = [a / b for a, b in zip(deaths("cal_first", 30000, 30001), deaths("cal_all", 30000, 30001))]
    print("D: rate per run", d, flush=True)
    first = go("none", [None] * 4) + go("A", [law("method")] * 4)
    wait(first)
    wait(go("D", [law("random", r, end=30001) for r in d]) +
         [run(snap("B", k, law("method", end=40000), OUT / "A" / RUNS[k] / "snap_0040000.bin"), OUT / "B" / RUNS[k]) for k in range(4)])
    # C: one rate for all runs, matched to arm A's mean over 31,000-50,000 by short trials
    target, rate = mean(deaths("A", 31000, 50000)), 0.5
    for i in range(6):
        wait(go("cal_c", [law("random", rate)] * 4, "--epochs", 31000, "--set", "output.metrics_every=10"))
        got = mean(deaths("cal_c", 30200, 31000))
        print(f"C: rate {rate:.4f} kills {got:.1f} per epoch, arm A {target:.1f}", flush=True)
        if abs(got / target - 1) < 0.01:
            break
        rate = min(1.0, rate * target / got)
    wait(go("C", [law("random", rate)] * 4))
    print("C: realised", deaths("C", 31000, 50000), "A", deaths("A", 31000, 50000))

OPS = "<>{}-+.,[]"
ops = lambda cell: "".join(chr(b) for b in cell if chr(b) in OPS)
canon = lambda p: min(p, p[::-1])

def cells_of(path):
    d = Path(path).read_bytes()
    n, = struct.unpack_from("<Q", d, 8)
    mem = d[40 + n:40 + n + 4096 * 64]  # magic, length, config, epoch, rng, length
    return [mem[i:i + 64] for i in range(0, len(mem), 64)]

def profile(path, top):
    out = subprocess.run([BIN, "profile", path, "--top", str(top)], capture_output=True, text=True, check=True).stdout
    return list(csv.DictReader(out.splitlines()))

def report(lo=31000, hi=50000):
    """Per arm and run, over the rows lo < epoch <= hi; solo numbers from the 20 commonest programs of every 5,000-epoch snapshot."""
    from statistics import mean, median
    for arm in sys.argv[3:] or ("none", "A", "B", "C", "D"):
        for n in RUNS:
            d = OUT / arm / n
            every = rows(d)
            r = [x for x in every if lo < int(x["epoch"]) <= hi]
            m = lambda k: mean(float(x[k]) for x in r)
            occ, share = {int(x["epoch"]): int(x["occupied"]) for x in every}, {}
            for x in rows(d, "methods.csv"):
                share.setdefault(x["method"], {})[int(x["epoch"])] = int(x["count"]) / max(occ[int(x["epoch"])], 1)
            # methods over 10% of occupied cells: longest unbroken stay (rows are 100 epochs apart)
            stays = []
            for k, v in share.items():
                best = run_ = 0
                for e in sorted(occ):
                    run_ = run_ + 1 if v.get(e, 0) > 0.1 else 0
                    best = max(best, run_)
                if best:
                    first = next(e for e in sorted(occ) if v.get(e, 0) > 0.1)
                    stays.append((k, (best - 1) * 100, first, mean(v.get(e, 0) for e in occ if lo < e <= hi)))
            ps = [p for e in range(35000, 50001, 5000) if (q := d / f"snap_{e:07}.bin").exists() for p in profile(q, 20)]
            ok = [p for p in ps if p["solo_first"] == "1" and p["solo_second"] == "1"]
            cost = [int(p["cost_first"]) for p in ok]
            print(f"{arm:4} {n} {'survived' if survived(d) else 'EXTINCT '} live {m('live'):5.0f} (min {min(int(x['live']) for x in every)})  disease deaths {m('disease_deaths'):6.1f}  all deaths {m('deaths'):4.0f}  "
                  f"no method {m('no_method_share'):.1%}  eff.prog {m('eff_genotypes'):5.1f}  top prog {mean(int(x['top_genotype']) / max(int(x['live']), 1) for x in r):.2f}  fid {m('faithful') / m('copies'):.2f}  "
                  f"solo cost {median(cost):.0f}, stops {sum(c < 8192 for c in cost) / len(cost):.0%}, solo ok {len(ok)}/{len(ps)} | "
                  + "; ".join(f"{k} from {f}, {b} epochs, mean {a:.0%}" for k, b, f, a in sorted(stays, key=lambda x: -x[3])), flush=True)

def look(cell, cap=1500):
    """`cell` run alone on the Python machine: (method, net copying, share of writes that repeat the last one's place, tape after).
    Net copying: the method you get from where each byte the partner ends up with came from, so repeats do not count."""
    from day4_clips import collide  # needs pillow and numpy; reads sys.argv[1] as BIN, as here
    sg = lambda d: (d % 128) - 128 if d % 128 > 64 else d % 128
    log = collide(cell, bytes(64), cap)
    w = [((h0, h1) if op == "." else (h1, h0)) for t, _, h0, h1, op, _ in log[:1500] if t == 0 and op in ".,"]
    w = [x for x in w if x[1] >= 64]
    c = Counter((sg(b[0] - a[0]), sg(b[1] - a[1])) for a, b in zip(w, w[1:]))
    top = max(c.values(), default=0)
    method = min(k for k, v in c.items() if v == top) if sum(c.values()) >= 32 else None
    src = {to: frm for frm, to in w[:130]}  # about one pass, the last write to each place wins
    net = Counter((sg(src[p] - src[p + 1]), -1) for p in src if p + 1 in src)
    return method, net.most_common(1)[0][0] if net else None, sum(a[1] == b[1] for a, b in zip(w, w[1:])) / max(len(w) - 1, 1), log[-1][5]

def check():
    """What the non-standard methods really do. Samples cells of arm A, runs each alone on a Python copy of the machine
    (scripts/day4_clips.py, needs `uv run --with pillow --with numpy`), and asks: where does each byte the partner ends up
    with come from, how many writes repeat the last one, and which method has the offspring?"""
    import random
    for n in RUNS:
        tally, kids, reps = Counter(), Counter(), {}
        for e in (31000, 35000, 40000, 45000, 50000):
            cells = [c for c in cells_of(OUT / "A" / n / f"snap_{e:07}.bin") if any(c)]
            for c in random.Random(e).sample(cells, 200):
                method, net, rep, end = look(c, 1500)
                tally[method, net] += 1
                reps.setdefault(method, []).append(rep)
                child = end[64:]
                if method and canon(ops(child)) == canon(ops(c)):
                    kids[method, look(child, 1500)[0]] += 1
        print(n, "of 1,000 cells, (method, net copying):", tally.most_common(6))
        print("   repeated writes:", {k: round(sum(v) / len(v), 2) for k, v in reps.items() if len(v) >= 20}, " (parent method, exact child's method):", kids.most_common(6), flush=True)

def parasites():
    """Programs that cannot copy alone but spread by using others? First: do programs with no method persist? Then: who are
    the sources of the copies that the engine calls hijacked (mostly written by the target's own pointer)?"""
    from day4_clips import collide, events
    for n in RUNS:
        d, seen, prev, kept = OUT / "A" / n, 0, set(), 0
        for e in range(31000, 50001, 1000):
            none = {canon("".join(c for c in p["program"] if c in OPS)): int(p["count"]) for p in profile(d / f"snap_{e:07}.bin", 200) if p["method"] == ""}
            big = {k for k, v in none.items() if v >= 4}
            seen, kept, prev = seen + len(big), kept + len(big & prev), set(none)
        r = [x for x in rows(d) if int(x["epoch"]) > 31000]
        share = sum(int(x["hijacks"]) for x in r) / sum(int(x["copies"]) for x in r)
        e = max(range(31000, 50000, 1000), key=lambda e: sum(int(x["hijacks"]) for x in r if e <= int(x["epoch"]) < e + 1000))
        w = OUT / "hijacks" / n
        wait([run(d / f"snap_{e:07}.bin", w, "--epochs", e + 4, "--set", "output.snapshot_every=1", "--set", "output.events_every=1")])
        who = Counter()
        for k, pairs in events(w / "events.bin").items():
            cells = cells_of(d / f"snap_{e:07}.bin" if k == e else w / f"snap_{k:07}.bin")
            for a, b, steps, *flow in pairs:
                pair = cells[a], cells[b]
                if 2 in flow and all(map(any, pair)):
                    copies = Counter((t, (h1 if op == "." else h0) // 64) for t, _, h0, h1, op, _ in collide(*pair, steps) if op in ".,")
                    for side in (0, 1):
                        if flow[side] == 2 and not copies[1 - side, side] >= max(copies[side, side], 1):
                            who[look(pair[1 - side])[0], look(pair[side])[0]] += 1
        print(f"{n}: programs with no method and >= 4 cells: {seen} in 20 snapshots, {kept} of them already there 1,000 epochs earlier; hijacked copies {share:.1%} of all; "
              f"epochs {e}-{e + 4}, hijacks by (source's method, target's method): {who.most_common(5)}", flush=True)

def invade(tag, present, source, top, copies=400, t=20):
    """Mean paired lineage fitness w at epoch t per source rank, 16 forks (as in scripts/disguise.py)."""
    from math import log
    from statistics import mean, stdev
    out = OUT / "invade" / f"{tag}.csv"
    if not out.exists():
        out.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run([BIN, "invade", present, "--from", source, "--top", str(top), "--reps", "16", "--epochs", str(t), "--every", str(t),
                        "--copies", str(copies), "--threads", "10", "--out", out], check=True, stderr=subprocess.DEVNULL)
    v = {(r["rank"], r["rep"]): log(float(r["marked"]) + 0.5 / copies) for r in rows(OUT / "invade", f"{tag}.csv") if r["t"] == str(t)}
    ws = [[w - v["", rep] for (k, rep), w in v.items() if k == str(rank)] for rank in range(top)]
    return [(mean(w), stdev(w) / 4) for w in ws]

def assay():
    """Are the escaped programs better copiers, or only immune? And is one extra instruction enough to escape?"""
    from statistics import mean
    f = lambda w: f"{w[0]:+.2f} ({w[1]:.2f})"
    for k, n in enumerate(RUNS):
        old, new = OUT / "none" / n / "final.bin", sick(OUT / "A" / n / "final.bin", OUT / "invade" / f"new_{k}.bin", None)
        w = {t: invade(f"{t}_{k}", p, s, 3) for t, p, s in (("new_into_old", old, new), ("old_into_old", old, old), ("old_into_new", new, old), ("new_into_new", new, new))}
        a = {t: mean(x[0] for x in v) for t, v in w.items()}
        print(f"{n} disease off, epoch 50,000: " + "  ".join(f"{t} {x:+.2f}" for t, x in a.items())
              + f"   A_d {(a['new_into_old'] - a['old_into_old']) - (a['old_into_new'] - a['new_into_new']):+.2f}")
        # by hand: the dominant of 30,000 as it was, writing twice at one end, writing twice at both
        base_snap = LD / n / "snap_0030000.bin"
        cells = cells_of(base_snap)
        top = Counter(canon(ops(c)) for c in cells if any(c)).most_common(1)[0][0]
        base = next(c for c in cells if canon(ops(c)) == top and 0 not in c and b"{.>]" in c and b"]>.{" in c and c[c.index(b"{.>]") + 4] not in OPS.encode())
        one = base.replace(b"{.>]" + base[base.index(b"{.>]") + 4:][:1], b"{..>]", 1)
        i = one.index(b"]>.{")
        both = one[:i - 1] + b"]>..{" + one[i + 4:]
        assert len(one) == len(both) == 64
        d = bytearray(base_snap.read_bytes())
        m, = struct.unpack_from("<Q", d, 8)
        mem = b"".join(c * (4 - j) for j, c in enumerate((base, one, both)))
        d[40 + m:40 + m + 4096 * 64] = mem.ljust(4096 * 64, b"\0")
        hand = OUT / "invade" / f"hand_{k}.bin"
        hand.write_bytes(d)
        print("   by hand:", [(p["program"].strip(), p["method"], p["solo_first"] + p["solo_second"], p["cost_first"]) for p in profile(hand, 3)])
        # the world 100 epochs after the crash, before anyone has escaped
        wait([run(sick(base_snap, OUT / "invade" / f"crash_{k}.bin", {"rate": 1.0, "start": 30000, "target": '"method"'}), OUT / "invade" / f"crash_{k}", "--epochs", 30100)])
        sickly = OUT / "invade" / f"crash_{k}" / "final.bin"
        cured = sick(sickly, OUT / "invade" / f"cured_{k}.bin", None)
        for t, p in (("on", sickly), ("off", cured)):
            print(f"   disease {t}, 40 copies into epoch 30,100, w at t = 20 (se): " + "  ".join(f"{x} {f(v)}" for x, v in zip(("as it was", "one end doubled", "both ends doubled"), invade(f"hand_{t}_{k}", p, hand, 3, copies=40))), flush=True)

if __name__ == "__main__":
    {"gate1": gate1, "screen": screen, "arms": arms, "report": report, "check": check, "parasites": parasites, "assay": assay}[sys.argv[2]]()
