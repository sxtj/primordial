# /// script
# dependencies = ["pillow", "numpy"]
# ///
"""Clips for Experiment 11 (RESEARCH.md), from runs/method (arms A and B), runs/long_death and runs/disease_same, run 2.

usage: uv run scripts/day5_clips.py BIN [NAME...]      (BIN: a frozen compute binary; NAME: e.g. 02 04)
Writes runs/day5_clips/*.mp4: 1024x1024, 30 fps, H.264, text and action inside the centre 576 px (x 224-800).
Drawing, colours, snapshot readers and the step-by-step machine come from scripts/day4_clips.py.
"""
import subprocess
from pathlib import Path
from PIL import Image, ImageDraw
import day4_clips as d4
import method_disease as md
from day4_clips import BG, BIN, DIM, N, READ, STRAY, WHITE, WRITE, canon, collide, events, film, ops, snap, text, wanted

R = "run_0002"
OFF, SAME, ON, STOP = Path("runs/long_death") / R, Path("runs/disease_same") / R, Path("runs/method/A") / R, Path("runs/method/B") / R
OUT = d4.OUT = Path("runs/day5_clips"); WORK = OUT / "work"
GREY, MID = (190, 190, 198), N // 2
LAW = {"rate": 1.0, "start": 30000, "target": '"method"'}
BLUE, ORANGE, AQUA = (0x33, 0x8c, 0xed), (0xe7, 0x66, 0x24), (0x00, 0xa8, 0x88)

def line(d, y, s, size, col=WHITE):
    """Centred text, shrunk if needed to stay inside the centre 576 px."""
    text(d, (MID, y), s, min(size, int(560 / 0.602 / max(len(s), 1))), col)

def record(tag, src, lo, hi, every=1, law=LAW):
    """Replay `src` under `law` to epoch lo, then on to hi with a snapshot, a metrics row and the events of every `every` epochs."""
    d = WORK / tag
    if not (d / "final.bin").exists():
        start = md.sick(src, WORK / f"{tag}_start.bin", law, epochs=hi)
        go = lambda snap, to, out, k: subprocess.run([BIN, "run", snap, "--epochs", str(to), "--out", out, "--set", f"output.snapshot_every={k}",
                                                      "--set", f"output.metrics_every={k}", "--set", f"output.events_every={k}"], check=True, stderr=subprocess.DEVNULL)
        if int(src.stem[5:]) < lo:
            go(start, lo, WORK / f"{tag}_lead", 0)
            start = WORK / f"{tag}_lead" / "final.bin"
        d.mkdir(parents=True, exist_ok=True)
        go(start, hi, d, every)
        (d / f"snap_{lo:07}.bin").write_bytes(Path(start).read_bytes())
    return d

# ---------- the whole world ----------

def world(d, epochs, hold, note):
    """The mosaic, 14 px per cell under a black header with the epoch and the number of living programs; `hold` frames per epoch."""
    live = {int(r["epoch"]): int(r["live"]) for r in md.rows(d)}
    for e in epochs:
        png = WORK / "frame.png"
        subprocess.run([BIN, "render", d / f"snap_{e:07}.bin", png, "--view", "genotype"], check=True)
        img = Image.new("RGB", (N, N), BG)
        img.paste(Image.open(png).convert("RGB").resize((64, 64), Image.NEAREST).resize((896, 896), Image.NEAREST), (64, 128))
        dr = ImageDraw.Draw(img)
        text(dr, (MID, 34), f"epoch {e:,}", 40)
        s, col = note(e)
        line(dr, 88, f"{live[e]:,} living programs" + (f" · {s}" if s else ""), 30, col)
        for _ in range(hold):
            yield img

def crash(tag, lo, hi, every, hold):
    d = record(f"crash_{tag}", ON.parents[2] / "long_death" / R / "snap_0029000.bin", lo, hi, every)
    return world(d, range(lo, hi + 1, every), hold, lambda e: ("disease on", STRAY) if e > 30000 else ("", GREY))

def stop(tag, lo, hi, every, hold):
    d = record(f"stop_{tag}", ON / "snap_0039000.bin", lo, hi, every, {**LAW, "end": 40000})
    return world(d, range(lo, hi + 1, every), hold, lambda e: ("disease on", STRAY) if e <= 40000 else ("disease off", AQUA))

# ---------- charts ----------

def chart(title, series, lo, hi, top, ticks, marks, unit="", frames=270):
    """Lines drawn left to right. series: [(label, colour, [(epoch, value)])]; marks: [(epoch, words)]."""
    x0, x1, y0, y1 = 306, 756, 250, 800
    X, Y = lambda e: x0 + (e - lo) / (hi - lo) * (x1 - x0), lambda v: y1 - v / top * (y1 - y0)
    base = Image.new("RGB", (N, N), BG); d = ImageDraw.Draw(base)
    for i, t in enumerate(title):
        line(d, 70 + 44 * i, t, 34 if i == 0 else 26, WHITE if i == 0 else GREY)
    for v in ticks:
        d.line([x0, Y(v), x1, Y(v)], fill=(48, 48, 48), width=1)
        text(d, (x0 - 12, Y(v)), f"{v:,}{unit}", 22, GREY, "rm")
    for e in (lo, (lo + hi) // 2, hi):
        text(d, (X(e), y1 + 28), f"{e:,}", 22, GREY)
    text(d, (MID, y1 + 62), "epoch", 22, GREY)
    for i, (label, col, _) in enumerate(series):
        y = y1 + 110 + 38 * i
        d.line([250, y, 290, y], fill=col, width=6)
        text(d, (304, y), label, 25, WHITE, "lm")
    for f in range(frames):
        img = base.copy(); d = ImageDraw.Draw(img)
        cut = lo + (hi - lo) * min(1, (f + 1) / (frames - 50))
        for e, words in marks:
            if cut >= e:
                d.line([X(e), y0 - 14, X(e), y1], fill=GREY, width=2)
                text(d, (X(e) + 8, y0 - 26), words, 22, GREY, "lm")
        for k, (_, col, pts) in enumerate(series):
            p = [(X(e), Y(v)) for e, v in pts if lo <= e <= cut]
            if len(p) > 1:
                d.line(p, fill=col, width=9 if k == 0 and len(series) == 3 else 4, joint="curve")  # two of the three overlap
                d.ellipse([p[-1][0] - 5, p[-1][1] - 5, p[-1][0] + 5, p[-1][1] + 5], fill=col)
        yield img

def live_chart():
    """Mean over the four seeds of the living programs, sampled every 100 epochs."""
    def mean(runs, floor=0):
        per = [{int(r["epoch"]): int(r["live"]) for r in md.rows(d) if int(r["epoch"]) >= floor} for d in runs]
        return {e: sum(p[e] for p in per) / len(per) for e in sorted(per[0])}
    names = md.RUNS
    off = mean([Path("runs/long_death") / n for n in names])
    day4 = mean([Path("runs/disease_same") / n for n in names])
    now = {e: v for e, v in off.items() if e < 30000} | mean([Path("runs/method/A") / n for n in names])  # identical before 30,000
    s = [("no disease", BLUE, off), ("kills identical programs (Day 4)", ORANGE, day4), ("kills the same way of copying", AQUA, now)]
    return chart(["living programs", "average of 4 runs, out of 4,096 cells"], [(a, c, list(p.items())) for a, c, p in s], 28000, 36000, 3000, (0, 1000, 2000, 3000), [(30000, "disease starts")])

def method_share(d, lo, hi, marks, title):
    occ = {int(r["epoch"]): int(r["occupied"]) for r in md.rows(d)}
    pts = {"+1/-1": dict.fromkeys(occ, 0), "+0/+0": dict.fromkeys(occ, 0)}
    for r in md.rows(d, "methods.csv"):
        if r["method"] in pts:
            pts[r["method"]][int(r["epoch"])] = 100 * int(r["count"]) / occ[int(r["epoch"])]
    return chart(title, [("writes each byte once", BLUE, list(pts["+1/-1"].items())), ("writes each byte twice", ORANGE, list(pts["+0/+0"].items()))],
                 lo, hi, 100, (0, 50, 100), marks, "%")

# ---------- single cells ----------

def loops(cell):
    """The copy loop's instructions, as in day4_clips, plus the loop that writes twice."""
    idx = [i for i, b in enumerate(cell) if chr(b) in d4.OPS]
    s = "".join(chr(cell[i]) for i in idx)
    return {idx[j + k] for m in ("[{.>]", "]>.{[", "[{..>]", "]>..{[") for j in range(len(s)) if s.startswith(m, j) for k in range(len(m))}

d4.loops = loops

def extra_write(cell):
    """Index of the second write in a loop that writes twice (None if no loop does)."""
    idx = [i for i, b in enumerate(cell) if chr(b) in d4.OPS]
    s = "".join(chr(cell[i]) for i in idx)
    return next((idx[s.index(m) + k] for m, k in (("[{..>]", 3), ("]>..{[", 2)) if m in s), None)

LX, RX, PX = 236, 532, 32

def fine(src, n, law=LAW):
    """`n` epochs from snapshot `src`, every epoch: ({epoch: cells}, {epoch: events})."""
    lo = int(src.stem[5:])
    d = record(f"fine_{lo}", src, lo, lo + n, 1, law)
    return {e: snap(d / f"snap_{e:07}.bin")[1] for e in range(lo, lo + n + 1)}, events(d / "events.bin")

def board(rows, note="", col=WHITE, head=""):
    """One or two rows of two cells. rows: [(title, title colour, left cell, right cell, marks, frame)]."""
    img = Image.new("RGB", (N, N), BG); d = ImageDraw.Draw(img)
    text(d, (MID, 50), head, 34, GREY)
    for i, (title, tcol, a, b, marks, frame) in enumerate(rows):
        y = (160 if len(rows) == 2 else 350) + 380 * i
        text(d, (MID, y - 36), title, 28, tcol)
        for x, cell, at_ in ((LX, a, 0), (RX, b, 64)):
            d4.cell_box(d, x, y, cell, PX, frame, [(p - at_, c) for p, c in marks if at_ <= p < at_ + 64])
            if (p := extra_write(cell)) is not None:
                text(d, (x + p % 8 * PX + PX // 2, y + p // 8 * PX + PX // 2), ".", int(PX * .78), STRAY)
    for i, t in enumerate(note.split("\n")):
        line(d, (870 if len(rows) == 2 else 700) + 48 * i, t, 34, col)
    return img

def at(log, i):
    """Tape after step i of a collision, and the first cell's own pointer and heads."""
    mine = next((s for s in reversed(log[:i + 1]) if s[0] == 0), log[0])
    return log[i][5], [(mine[1], (200, 200, 200)), (mine[2], READ), (mine[3], WRITE)]

def alike():
    """Two different programs with one method, killed on meeting in the first epoch of the disease."""
    cells, ev = fine(ON.parents[2] / "long_death" / R / "snap_0030000.bin", 2)
    m0, m1 = cells[30000], cells[30001]
    best = None
    for a, b, *_ in ev[30000]:
        p, q = ops(m0[a]), ops(m0[b])
        if any(m0[a]) and any(m0[b]) and not any(m1[a]) and not any(m1[b]) and p.startswith("[{.>]") and q.startswith("[{.>]") and canon(p) != canon(q):
            diff = sum(None in c for c in d4.align(p, q))
            if best is None or diff > best[0]:
                best = (diff, a, b)
    _, a, b = best
    la, lb = md.look(m0[a]), md.look(m0[b])
    assert la[0] == lb[0] == (1, -1), (la[0], lb[0])
    print(f"03: cells {a} and {b}, {best[0]} instructions apart, both method {la[0]}\n    {ops(m0[a])}\n    {ops(m0[b])}")
    logs = [collide(m0[c], bytes(64), 1500) for c in (a, b)]
    span = min(340, max(map(len, logs)))
    met = f"cell {a} meets cell {b}"
    for f in range(285):
        if f < 45:
            yield board([(met, GREY, m0[a], m0[b], (), DIM)], "two different programs", head="epoch 30,000")
        elif f < 175:
            i = round((f - 44) / 130 * span)
            rows = []
            for c, log in zip((a, b), logs):
                tape, marks = at(log, min(i, len(log)) - 1)
                rows.append((f"cell {c}, tested alone", GREY, tape[:64], tape[64:], marks, DIM))
            yield board(rows, "both read forwards (blue)\nand write backwards (orange)")
        elif f < 225:
            yield board([(met, STRAY, m0[a], m0[b], (), STRAY)], "different programs,\nsame way of copying", STRAY, "epoch 30,000")
        else:
            yield board([(met, STRAY, m1[a], m1[b], (), DIM)], "both die", STRAY, "epoch 30,001")

def copies(cells, ev, e, good):
    """Copies made in epoch e from a whole program into an empty cell, checked against the state the engine reached: [(from, to, steps)]."""
    now, then = cells[e], cells[e + 1]
    return [(a, b, n) for a, b, n, _, fb in ev[e] if any(now[a]) and not any(now[b]) and good(now[a])
            and ops(then[b]) == ops(now[a])[::-1] and ops(then[a]) == ops(now[a])]

def old_and_new():
    """The copy loop before the disease and after it, step for step, each copying itself into an empty cell."""
    rows_, logs = [], []
    for e, src, start, title in ((30000, OFF / "snap_0030000.bin", "[{.>]", "epoch 30,000: writes once"), (40000, ON / "snap_0040000.bin", "[{..>]", "epoch 40,000: writes twice")):
        cells, ev = fine(src, 2 if e == 30000 else 6)
        a, b, n = min(copies(cells, ev, e, lambda c: ops(c).startswith(start) and ".." not in ops(c)[-5:]), key=lambda x: next(i for i, c in enumerate(cells[e][x[0]]) if chr(c) == "["))
        log = collide(cells[e][a], cells[e][b], n)
        assert len(log) == n and sum(x != y for x, y in zip(log[-1][5], cells[e + 1][a] + cells[e + 1][b])) <= 2, "replay differs from the engine"
        rows_.append(title); logs.append(log)
        print(f"04a: epoch {e}, cell {a} into {b}, {n} steps, program {ops(cells[e][a])}, method {md.look(cells[e][a])[0]}")
    first = [next(i for i, s in enumerate(l) if s[0] == 0 and s[4] in ".,") for l in logs]
    for f in range(285):
        # slow at first, one step of its own pointer at a time; then the rest of the copy
        i = [k + f // 5 * 2 for k in first] if f < 130 else [k + 50 + round((f - 129) / 110 * 420) for k in first]
        rows = []
        for log, t, k, col in zip(logs, rows_, i, (WHITE, STRAY)):
            tape, marks = at(log, min(k, len(log) - 1))
            rows.append((t, col, tape[:64], tape[64:], marks if f < 240 else (), DIM))
        yield board(rows, "same copy loop,\none extra write" if f >= 60 else "")

def family():
    """Four generations: each copy comes out mirrored, so the end that writes twice leads every other time."""
    cells, ev = fine(ON / "snap_0040000.bin", 6)
    gen = [{a: b for a, b, _ in copies(cells, ev, e, lambda c: True)} for e in range(40000, 40003)]
    asym = lambda c: ops(c).startswith("[{..>]") and ops(c).endswith("]>.{[")
    a = next(a for a in gen[0] if asym(cells[40000][a]) and gen[0][a] in gen[1] and gen[1][gen[0][a]] in gen[2])
    chain = [(40000, a), (40001, gen[0][a]), (40002, gen[1][gen[0][a]]), (40003, gen[2][gen[1][gen[0][a]]])]
    progs = [ops(cells[e][c]) for e, c in chain]
    methods = [md.look(cells[e][c])[0] for e, c in chain]
    print("04b:", *zip(chain, progs, methods), sep="\n    ")
    assert methods == [(0, 0), (1, -1)] * 2
    px = min(36, 560 // max(map(len, progs)))
    for f in range(270):
        img = Image.new("RGB", (N, N), BG); d = ImageDraw.Draw(img)
        text(d, (MID, 70), "every copy comes out mirrored", 31)
        for i, ((e, c), p, m) in enumerate(zip(chain, progs, methods)):
            if f < 20 + 50 * i:
                break
            y, twice = 200 + 175 * i, m == (0, 0)
            text(d, (MID, y - 50), ("" if i == 0 else "its copy, ") + f"cell {c}, epoch {e:,}", 24, GREY)
            for j, ch in enumerate(p):
                lead = j < p.index("]") + 1
                text(d, (MID + (j - (len(p) - 1) / 2) * px, y), ch, int(px * 1.2), (ORANGE if twice else BLUE) if lead else DIM)
            text(d, (MID, y + 46), "writes twice" if twice else "writes once", 28, ORANGE if twice else BLUE)
        if f >= 200:
            for i, t in enumerate(("one program, two faces:", "parent and child never match")):
                line(d, 905 + 44 * i, t, 30)
        yield img

CLIPS = {
    "01_crash_slow": lambda: crash("slow", 29995, 30024, 1, 10),
    "01_crash_medium": lambda: crash("medium", 29940, 30210, 1, 1),
    "01_crash_fast": lambda: crash("fast", 29400, 32100, 10, 1),
    "02_living_chart": live_chart,
    "03_same_way_of_copying": alike,
    "04a_old_and_new_copier": old_and_new,
    "04b_two_faced_family": family,
    "04c_escape_chart": lambda: method_share(record("share", ON.parents[2] / "long_death" / R / "snap_0030000.bin", 30000, 32000, 10), 30000, 32000, [(30000, "disease starts")],
                                             ["how programs copy", "share of occupied cells, run 2"]),
    "05_disease_stops_medium": lambda: stop("medium", 39700, 42400, 10, 1),
    "05_disease_stops_chart": lambda: method_share(STOP, 40000, 50000, [(40000, "disease stops")], ["after the disease stops", "share of occupied cells, run 2"]),
}

if __name__ == "__main__":
    WORK.mkdir(parents=True, exist_ok=True)
    for name, gen in CLIPS.items():
        if wanted(name):
            film(name, gen())
