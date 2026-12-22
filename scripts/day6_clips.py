# /// script
# dependencies = ["pillow", "numpy"]
# ///
"""Clips for Experiment 12 (RESEARCH.md), from runs/net, runs/method/A and runs/long_death.

usage: uv run scripts/day6_clips.py BIN [NAME...]      (BIN: the binary named in runs/net/BIN; NAME: e.g. 02 04)
Writes runs/day6_clips/*.mp4: 1024x1024, 30 fps, H.264, text and action inside the centre 576 px (x 224-800).
Drawing, snapshot readers and the step-by-step machine come from scripts/day4_clips.py and scripts/day5_clips.py.
"""
import colorsys
from pathlib import Path
from PIL import Image, ImageDraw
import day4_clips as d4
import day5_clips as d5
import method_disease as md
import net_disease as nd
from day4_clips import BG, DIM, N, STRAY, WHITE, collide, film, ops, snap, text, wanted
from day5_clips import AQUA, GREY, line

OUT = d4.OUT = Path("runs/day6_clips"); WORK = OUT / "work"
MID, LO, HI = N // 2, 224, 800
MIRROR, GOLD, DEBRIS = (64, 110, 200), (255, 200, 40), (52, 52, 58)
COLOUR = {"mirrored": MIRROR, "forward": GOLD, "other": DEBRIS, "none": DEBRIS}

# ---------- four worlds at once ----------

def record(tag, starts, hi, every=1):
    """Each start snapshot run on to `hi`, with a snapshot and a metrics row every `every` epochs."""
    dirs = [WORK / tag / n for n in md.RUNS]
    if not all((d / "final.bin").exists() for d in dirs):
        md.wait([md.run(s, d, "--epochs", hi, "--set", f"output.snapshot_every={every}", "--set", f"output.metrics_every={every}") for s, d in zip(starts, dirs)])
        for s, d in zip(starts, dirs):
            (d / f"snap_{nd.rows_epoch(s):07}.bin").write_bytes(Path(s).read_bytes())
    return dirs

def board(cells):
    """One world, 4 px per cell: a square per program, coloured by how its copies come out."""
    img = Image.new("RGB", (64, 64), BG)
    img.putdata([COLOUR[nd.net_of(c)] if any(c) else BG for c in cells])
    img = img.resize((256, 256), Image.NEAREST); d = ImageDraw.Draw(img)
    for i in range(4, 256, 4):
        d.line([i, 0, i, 255], fill=BG); d.line([0, i, 255, i], fill=BG)
    return img

def four(dirs, epochs, hold, head, under, legend=()):
    """The four worlds side by side. hold: frames per epoch shown; head(e): (text, colour) lines; under(row): (text, colour) below a world."""
    stats = [{int(r["epoch"]): r for r in md.rows(d)} for d in dirs]
    for e in epochs:
        img = Image.new("RGB", (N, N), BG); d = ImageDraw.Draw(img)
        for i, (s, col) in enumerate(head(e)):
            line(d, 62 + 50 * i, s, 38 if i == 0 else 30, col)
        for k, run in enumerate(dirs):
            x, y = 244 + 280 * (k % 2), 180 + 340 * (k // 2)
            cells, r = snap(run / f"snap_{e:07}.bin")[1], stats[k][e]
            assert sum(nd.net_of(c) == "forward" for c in cells if any(c)) == int(r["net_forward"]), "drawn classes differ from the engine's"
            img.paste(board(cells), (x, y))
            s, col = under(r)
            text(d, (x + 128, y + 280), s, 24, col)
        for i, (s, col) in enumerate(legend):
            y = 890 + 42 * i
            d.rectangle([250, y - 9, 268, y + 9], fill=col)
            text(d, (284, y), s, 24, WHITE, "lm")
        for _ in range(hold):
            yield img

LEGEND = (("copies come out backwards", MIRROR), ("copies come out forwards", GOLD))
living = lambda r: (f"{int(r['live']):,} living", GREY)

def crash():
    dirs = record("crash", [md.sick(md.LD / n / "snap_0029000.bin", WORK / f"crash_{k}.bin", nd.NET) for k, n in enumerate(md.RUNS)], 30030)
    head = lambda e: (("4 worlds, same test", WHITE), (f"step {e:,}" + (" · disease on" if e > 30000 else ""), STRAY if e > 30000 else GREY))
    return four(dirs, range(29994, 30025), 9, head, living, LEGEND[:1])

def nobody():
    """Arm A, every snapshot (1,000 epochs apart). The count of ways out is checked on every metrics row, not only the ones shown."""
    dirs = [nd.OUT / "A" / n for n in md.RUNS]
    ways = max(int(r["net_forward"]) for d in dirs for r in md.rows(d))
    print(f"02: most forward cells in any row of arm A: {ways}")
    def head(e):
        return ("looking for a way out", WHITE), (f"{e - 30000:,} steps with the disease", STRAY)
    assert ways < 41, "a forward copier spread: the caption would be wrong"
    found = lambda r: ("no way out yet", GREY) if int(r["epoch"]) < 50000 else ("never found one", STRAY)
    for i, e in enumerate(range(31000, 50001, 1000)):
        yield from four(dirs, [e], 9 if e < 50000 else 90, head, found, LEGEND)

def handed(tag, law):
    src = [nd.OUT / "check" / f"crash_{k}" / "final.bin" if law else md.sick(md.LD / n / "snap_0030000.bin", WORK / f"{tag}_{k}.bin", None) for k, n in enumerate(md.RUNS)]
    dirs = record(tag, [nd.planted(p, WORK / f"{tag}_start_{k}.bin", nd.FORWARD["short"], 40) for k, p in enumerate(src)], nd.rows_epoch(src[0]) + 40)
    lo = nd.rows_epoch(src[0])
    print(tag, [[(int(r["epoch"]) - lo, int(r["net_mirrored"]), int(r["net_forward"])) for r in md.rows(d) if int(r["epoch"]) - lo in (0, 5, 10, 15, 20, 30, 40)] for d in dirs])
    head = lambda e: (("add 40 forward copiers", GOLD), (f"step {e - lo}" + (" · disease on" if law else " · no disease"), STRAY if law else AQUA))
    count = lambda r: (f"{int(r['net_forward']):,}", GOLD if int(r["net_forward"]) else GREY)
    yield from four(dirs, [lo], 45, head, count, LEGEND)
    yield from four(dirs, range(lo + 1, lo + 31), 6, head, count, LEGEND)
    yield from four(dirs, [lo + 40], 75, head, count, LEGEND)

# ---------- where the bytes land ----------

rainbow = lambda i, dim=1.0: tuple(int(255 * dim * v) for v in colorsys.hsv_to_rgb(i / 64 * 0.83, 0.75, 1))

def landing(cell):
    """The copies `cell` makes into an empty partner, in order: [(step, source byte, place)]; a place may be written more than once."""
    out = []
    for i, (_, _, h0, h1, op, _) in enumerate(collide(cell, bytes(64), 1500)):
        if op in ".,":
            a, b = (h0, h1) if op == "." else (h1, h0)
            if a < 64 <= b:
                out.append((i, a, b - 64))
    return out

def strips(d, y, writes, title, col=WHITE, gap=150):
    """The program as a rainbow of its 64 bytes, its copy below, and a line from every byte to where it landed."""
    X = lambda i: LO + 9 * i
    text(d, (MID, y - 34), title, 28, col)
    for i in range(64):
        d.rectangle([X(i), y, X(i) + 7, y + 36], fill=rainbow(i))
        d.rectangle([X(i), y + 36 + gap, X(i) + 7, y + 72 + gap], outline=(48, 48, 52))
    last = {to: a for _, a, to in writes}
    for to, a in last.items():
        d.line([X(a) + 3, y + 38, X(to) + 3, y + 34 + gap], fill=rainbow(a, 0.75), width=2)
        d.rectangle([X(to), y + 36 + gap, X(to) + 7, y + 72 + gap], fill=rainbow(a))

def real(path, good):
    """The commonest program in a snapshot that passes `good`, copies all 64 bytes and is not cut short."""
    from collections import Counter
    c = Counter(c for c in snap(path)[1] if any(c) and good(ops(c)))
    return next(c for c, _ in c.most_common() if len({to for _, _, to in landing(c)}) >= 63)

PLAIN = lambda: real("runs/long_death/run_0002/snap_0030000.bin", lambda p: p.startswith("[{.>]"))
CHEAT = lambda: real("runs/method/A/run_0002/snap_0040000.bin", lambda p: p.startswith("[{..>]"))

def test_fixed():
    """The copier, the cheat that writes twice, and the two tests' verdicts on the pair."""
    a, b = PLAIN(), CHEAT()
    assert (md.look(a)[0], md.look(b)[0]) == ((1, -1), (0, 0)) and nd.net_of(a) == nd.net_of(b) == "mirrored"
    print(f"01: {ops(a)} and {ops(b)}: old test {md.look(a)[0]} and {md.look(b)[0]}, new test mirrored and mirrored")
    wa, wb = landing(a), landing(b)
    for f in range(330):
        img = Image.new("RGB", (N, N), BG); d = ImageDraw.Draw(img)
        p = min(1, f / 110)
        strips(d, 130, wa[:round(p * len(wa[:64]))], "the original")
        strips(d, 470, wb[:round(p * len(wb[:128]))], "the cheat: writes everything twice", STRAY)
        if 120 <= f < 200:
            line(d, 800, "old test: how did it move?", 32, GREY); line(d, 856, "“different”", 44, STRAY)
        elif f >= 200:
            line(d, 800, "new test: where did it land?", 32, WHITE)
            line(d, 856, "same place. same copy.", 40, AQUA)
        yield img

def by_hand():
    """What evolution's copier does and what the hand-made one does."""
    a, b = PLAIN(), nd.FORWARD["whole"]
    assert (nd.net_of(a), nd.net_of(b)) == ("mirrored", "forward")
    print(f"03: {ops(a)} mirrored, {ops(b)} forward, copies {len({t for _, _, t in landing(b)})} bytes")
    wa, wb = landing(a)[:64], landing(b)[:64]
    for f in range(270):
        img = Image.new("RGB", (N, N), BG); d = ImageDraw.Draw(img)
        strips(d, 150, wa[:round(min(1, f / 60) * len(wa))], "evolution's copies: backwards", MIRROR)
        if f >= 70:
            strips(d, 500, wb[:round(min(1, (f - 70) / 90) * len(wb))], "written by hand: forwards", GOLD)
        if f >= 175:
            line(d, 850, "evolution never found this", 34, WHITE)
        yield img

def race():
    """Forward copiers in the four worlds: arm A (evolution alone) and 40 handed over at step 100."""
    lo = 30100
    hand = [(int(r["epoch"]) - lo, [int(r["net_forward"])]) for r in md.rows(WORK / "handed_on" / md.RUNS[0])]
    for d_ in (WORK / "handed_on" / n for n in md.RUNS[1:]):
        for p, r in zip(hand, md.rows(d_)):
            p[1].append(int(r["net_forward"]))
    pick = lambda k: [(e, v[k]) for e, v in hand]
    ends = [pick(k)[20][1] for k in range(4)]
    assert ends[1] < 100 < 1000 < min(ends[0], ends[2], ends[3]), ends
    series = [("worlds 1, 3 and 4", GOLD, pick(0)), ("world 2", (90, 140, 240), pick(1)), ("", GOLD, pick(2)), ("", GOLD, pick(3))]
    for img in d5.chart(["40 hand-written copiers per world", "cells that copy forwards, disease on"], series, 0, 40, 1600, (0, 400, 800, 1200, 1600), []):
        ImageDraw.Draw(img).rectangle([0, 968, N, N], fill=BG)  # two legend lines are enough
        yield img

# ---------- the defence ----------

def loop_heat(path):
    """Share of the backwards copiers of a snapshot that keep a copy-loop instruction at each of the 64 bytes."""
    cells = [c for c in snap(path)[1] if any(c) and nd.net_of(c) == "mirrored"]
    n = [0] * 64
    for c in cells:
        for i in d5.loops(c):
            n[i] += 1
    return [x / max(len(cells), 1) for x in n]

def migration():
    """Where the evolved programs keep their copy loop, alone with the disease (arm A) and with forward copiers handed over (H_on)."""
    lo, hi, every = 30100, 33000, 50
    alone = record("alone", [nd.OUT / "check" / f"crash_{k}" / "final.bin" for k in range(4)], hi, every)
    rival = record("rival", [nd.OUT / "H_on" / f"start_{k}.bin" for k in range(4)], hi, every)
    epochs = range(lo, hi + 1, every)
    heat = {(side, k, e): loop_heat(d / f"snap_{e:07}.bin") for side, dirs in (("a", alone), ("r", rival)) for k, d in enumerate(dirs) for e in epochs}
    mid = lambda side, k, e: sum(heat[side, k, e][16:48]) / max(sum(heat[side, k, e]), 1e-9)
    print("06: share of loop instructions in the middle half, start and end:", {(s_, k + 1): (round(mid(s_, k, lo), 2), round(mid(s_, k, hi), 2)) for s_ in "ar" for k in range(4)})
    for e in epochs:
        img = Image.new("RGB", (N, N), BG); d = ImageDraw.Draw(img)
        line(d, 62, "where they keep the copy loop", 34); line(d, 108, f"{e - lo:,} steps later", 28, GREY)
        for x, s, col in ((236, "without a rival", MIRROR), (532, "with a rival", GOLD)):
            text(d, (x + 128, 180), s, 24, col)
            for k in range(4):
                y = 220 + 165 * k
                d.rectangle([x, y, x + 255, y + 90], fill=(16, 16, 22))
                for b, v in enumerate(heat["a" if x == 236 else "r", k, e]):
                    d.rectangle([x + 4 * b, y, x + 4 * b + 3, y + 90], fill=tuple(int(16 + (c - 16) * min(1, 1.3 * v) ** 0.6) for c in (110, 170, 255)))
                text(d, (x + 2, y + 112), "edge", 20, GREY, "lm"); text(d, (x + 128, y + 112), "middle", 20, GREY); text(d, (x + 254, y + 112), "edge", 20, GREY, "rm")
        line(d, 900, "each bar is one world's programs, start to end", 24, GREY)
        for _ in range(4 if e < hi else 70):
            yield img

def owners(a, b, budget=4096):
    """The collision of a (first) and b, step by step: (tape, whose byte sits in each of the 128 places: 0 or 1)."""
    own, out = [0] * 64 + [1] * 64, []
    for _, _, h0, h1, op, tape in collide(a, b, budget):
        if op in ".,":
            frm, to = (h0, h1) if op == "." else (h1, h0)
            own = own[:]; own[to] = own[frm]
        out.append((tape, own))
    return out

def duel():
    """The same forward copier meets an evolved program from before (loop at the edge) and one that evolved next to forward copiers (middle)."""
    from collections import Counter
    rival = nd.FORWARD["short"]
    pick = lambda path: next(c for c, _ in Counter(c for c in snap(path)[1] if any(c)).most_common() if nd.net_of(c) == "mirrored" and md.ops(c).count("{.>]") == 1)
    rows_ = []
    for title, path, want in (("before: loop at the edge", md.LD / "run_0000" / "snap_0030000.bin", "forward"), ("after: loop in the middle", nd.OUT / "H_on" / "run_0000" / "final.bin", "mirrored")):
        c = pick(path); log = owners(rival, c)
        for t in (log[-1][0], log[min(520, len(log) - 1)][0], owners(c, rival)[-1][0]):  # the end, the last frame, the other order
            assert nd.net_of(t[:64]) == nd.net_of(t[64:]) == want, (title, nd.net_of(t[:64]), nd.net_of(t[64:]))
        print(f"07: {title}: {ops(c)}, loop at bytes {sorted(d5.loops(c))}, {len(log)} steps, both cells end up {want}, in both orders")
        rows_.append((title, log, want))
    for f in range(330):
        img = Image.new("RGB", (N, N), BG); d = ImageDraw.Draw(img)
        i = 0 if f < 40 else round((f - 40) / 210 * 520)
        line(d, 62, "one meeting, in slow motion", 32, GREY)
        for r, (title, log, want) in enumerate(rows_):
            y = 190 + 340 * r
            tape, own = log[min(i, len(log) - 1)]
            text(d, (MID, y - 44), title, 30, WHITE)
            for h in (0, 1):
                hot = d5.loops(tape[64 * h:64 * h + 64])
                for b in range(64):
                    col = (GOLD, (90, 150, 255))[own[64 * h + b]]
                    if chr(tape[64 * h + b]) not in d4.OPS:
                        col = tuple(v // 4 for v in col)
                    x = LO + 9 * b
                    d.rectangle([x, y + 80 * h, x + 7, y + 80 * h + 60], fill=col)
                    if b in hot and own[64 * h + b]:
                        d.rectangle([x, y + 80 * h - 6, x + 7, y + 80 * h - 3], fill=WHITE)
            if f >= 262:
                line(d, y + 185, "both cells now hold the rival" if want == "forward" else "both cells now hold the defender", 30, GOLD if want == "forward" else (90, 150, 255))
        for j, (s, col) in enumerate((("hand-written rival", GOLD), ("evolved program (white marks: its copy loop)", (90, 150, 255)))):
            d.rectangle([232, 880 + 42 * j - 9, 250, 880 + 42 * j + 9], fill=col)
            text(d, (262, 880 + 42 * j), s, 20, WHITE, "lm")
        yield img

def comeback():
    """Arm H_on to the end: the forward copiers spread, then the backwards ones win the boards back."""
    near = record("rival", [nd.OUT / "H_on" / f"start_{k}.bin" for k in range(4)], 33000, 50)
    far = [nd.OUT / "H_on" / n for n in md.RUNS]
    share = [int(md.rows(d)[-1]["net_mirrored"]) / int(md.rows(d)[-1]["occupied"]) for d in far]
    print("08: backwards copiers at 50,000, share of occupied cells:", [round(x, 2) for x in share])
    assert min(share) > 0.6, "not a comeback in every world"
    head = lambda e: (("then the old kind came back", MIRROR), (f"{e - 30100:,} steps after the rivals", GOLD))
    count = lambda r: (f"{int(r['net_forward']):,} forwards", GOLD if int(r["net_forward"]) else GREY)
    yield from four(near, [30200], 30, head, count, LEGEND)
    yield from four(near, range(30300, 33000, 100), 3, head, count, LEGEND)
    yield from four(far, range(33000, 50000, 1000), 5, head, count, LEGEND)
    yield from four(far, [50000], 75, head, count, LEGEND)

CLIPS = {
    "01_test_fixed": test_fixed,
    "02_four_worlds_crash": crash,
    "02_nobody_finds_it": nobody,
    "03_evolved_and_handmade": by_hand,
    "04_handed_over_disease_on": lambda: handed("handed_on", True),
    "04_handed_over_no_disease": lambda: handed("handed_off", False),
    "05_race_chart": race,
    "06_loop_moves_inward": migration,
    "07_edge_and_middle_duel": duel,
    "08_comeback": comeback,
}

if __name__ == "__main__":
    WORK.mkdir(parents=True, exist_ok=True)
    for name, gen in CLIPS.items():
        if wanted(name):
            film(name, gen())
