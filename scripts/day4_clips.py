# /// script
# dependencies = ["pillow", "numpy"]
# ///
"""Clips for Experiment 10 (RESEARCH.md), from runs/long_death and runs/disease_same, run 2.

usage: uv run scripts/day4_clips.py BIN [NAME...]      (BIN: a frozen compute binary; NAME: e.g. 03 05)
Writes runs/day4_clips/*.mp4: 1024x1024, 30 fps, H.264. Intermediate runs go to runs/day4_clips/work.
Everything drawn comes from snapshots, events and abundant.csv; collisions are re-run step by step
here and checked against the state the engine reached.
"""
import csv, struct, subprocess, sys
from collections import Counter, defaultdict
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFont

BIN, ONLY = sys.argv[1], sys.argv[2:]
OFF, ON = Path("runs/long_death/run_0002"), Path("runs/disease_same/run_0002")
OUT = Path("runs/day4_clips"); WORK = OUT / "work"
N, FPS = 1024, 30
BG, DIM, WHITE = (0, 0, 0), (70, 70, 78), (255, 255, 255)
LOOP, STRAY, READ, WRITE = (255, 214, 64), (255, 92, 120), (70, 200, 255), (255, 140, 40)
OPS = "<>{}-+.,[]"
font = lambda s: ImageFont.truetype("/System/Library/Fonts/Menlo.ttc", s, index=1)
wanted = lambda n: not ONLY or any(n.startswith(o) for o in ONLY)

# ---------- data ----------

def snap(path):
    """(epoch, cells) of a snapshot; layout in Universe::save."""
    d = open(path, "rb").read()
    n, = struct.unpack_from("<Q", d, 8)
    o = 16 + n
    epoch, _, ml = struct.unpack_from("<QQQ", d, o)
    mem = d[o + 24:o + 24 + ml]
    return epoch, [mem[i:i + 64] for i in range(0, ml, 64)]

def events(path):
    """{epoch before the step: [(a, b, steps, flow into a, flow into b)]}; layout in Universe::write_events."""
    d, o, out = open(path, "rb").read(), 0, {}
    while o < len(d):
        e, c, m, k = struct.unpack_from("<QIII", d, o + 4)
        o += 24
        rec = (struct.unpack_from("<IIIIHHHBxHHBBxx", d, o + 32 * i) for i in range(c))
        out[e - 1] = [(r[0], r[1], r[2], r[10], r[11]) for r in rec]
        o += 32 * c + 4 * (m + k)
    return out

ops = lambda cell: "".join(chr(b) for b in cell if chr(b) in OPS)
canon = lambda s: min(s, s[::-1])
same = lambda a, b: any(a) and any(b) and canon(ops(a)) == canon(ops(b))

def mix(z):
    M = (1 << 64) - 1
    z = (z ^ z >> 30) * 0xBF58476D1CE4E5B9 & M
    z = (z ^ z >> 27) * 0x94D049BB133111EB & M
    return z ^ z >> 31

def colour(gid):
    """render::genotype_colour, so a program has the same colour in every clip."""
    part = lambda s: (gid >> s & 0xFFFF) / 65536
    white, value, t = 0.45 * part(16), 0.65 + 0.35 * part(32), part(48)
    f = lambda o: min(max(abs((t + o) % 1 * 6 - 3) - 1, 0), 1) * 255
    return tuple(int((int(f(o)) * (1 - white) + 255 * white) * value) for o in (0, 2 / 3, 1 / 3))

def collide(first, second, budget=8192):
    """The concurrent machine (machine.rs, exec_concurrent), one tuple per step: (thread, ip, h0, h1, op, tape after)."""
    tape, n = bytearray(first + second), 128
    st, on, t, log = [[0, 0, 0], [0, 0, 0]], [True, True], 1, []
    def partner(base, j, d):
        depth = 0
        while 0 <= j < n:
            depth += {91: 1, 93: -1}.get(tape[(base + j) % n], 0)
            if depth == 0:
                return j
            j += d
    while any(on) and len(log) < budget:
        t = 1 - t if on[1 - t] else t
        base, (ip, h0, h1) = t * 64, st[t]
        if ip >= n:
            on[t] = False
            continue
        pip, p0, p1 = (base + ip) % n, (base + h0) % n, (base + h1) % n
        op = chr(tape[pip])
        if op in "<>": h0 = (h0 + (1 if op == ">" else -1)) % n
        elif op in "{}": h1 = (h1 + (1 if op == "}" else -1)) % n
        elif op in "-+": tape[p0] = (tape[p0] + (1 if op == "+" else -1)) % 256
        elif op == ".": tape[p1] = tape[p0]
        elif op == ",": tape[p0] = tape[p1]
        elif (op == "[" and tape[p0] == 0) or (op == "]" and tape[p0] != 0):
            ip = partner(base, ip, 1 if op == "[" else -1)
        log.append((t, pip, p0, p1, op, bytes(tape)))
        if ip is None:
            on[t] = False
        else:
            st[t] = [ip + 1, h0, h1]
    return log

# ---------- drawing ----------

DIGITS = [0x7B6F, 0x2C97, 0x73E7, 0x73CF, 0x5BC9, 0x79CF, 0x79EF, 0x7249, 0x7BEF, 0x7BCF]  # render::stamp

def stamp(img, n, k=6):
    d = ImageDraw.Draw(img)
    for i, c in enumerate(str(n)):
        for r in range(5):
            for q in range(3):
                if DIGITS[int(c)] >> (14 - r * 3 - q) & 1:
                    x, y = (i * 4 + 1 + q) * k, (r + 1) * k
                    d.rectangle([x, y, x + k - 1, y + k - 1], fill=WHITE)

def film(name, frames):
    path = OUT / f"{name}.mp4"
    ff = subprocess.Popen(["ffmpeg", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{N}x{N}", "-r", str(FPS), "-i", "-",
                           "-c:v", "libx264", "-preset", "medium", "-crf", "14", "-pix_fmt", "yuv420p", "-movflags", "+faststart", path], stdin=subprocess.PIPE)
    k = 0
    for img in frames:
        ff.stdin.write(img.tobytes()); k += 1
    ff.stdin.close()
    assert ff.wait() == 0
    print(f"{path}: {k} frames, {k / FPS:.1f} s")

def text(d, xy, s, size, fill=WHITE, anchor="mm"):
    d.text(xy, s, font=font(size), fill=fill, anchor=anchor)

def loops(cell):
    """Indices of the copy loop's instructions, [{.>] or its mirror, in a cell."""
    idx = [i for i, b in enumerate(cell) if chr(b) in OPS]
    s = "".join(chr(cell[i]) for i in idx)
    return {idx[j + k] for m in ("[{.>]", "]>.{[") for j in range(len(s)) if s.startswith(m, j) for k in range(5)}

def cell_box(d, x, y, cell, px=56, frame=DIM, marks=()):
    """A cell as 8x8 bytes: instructions as glyphs, other data as a dot, zero bytes blank."""
    lit = loops(cell)
    for p, col in marks:
        cx, cy = x + p % 8 * px, y + p // 8 * px
        d.rectangle([cx + 2, cy + 2, cx + px - 3, cy + px - 3], fill=tuple(c // 3 for c in col), outline=col, width=4)
    for i, b in enumerate(cell):
        c = (x + i % 8 * px + px // 2, y + i // 8 * px + px // 2)
        if chr(b) in OPS:
            text(d, c, chr(b), int(px * .78), LOOP if i in lit else WHITE)
        elif b:
            d.ellipse([c[0] - 3, c[1] - 3, c[0] + 3, c[1] + 3], fill=DIM)
    d.rectangle([x - 6, y - 6, x + 8 * px + 5, y + 8 * px + 5], outline=frame, width=4)

LX, RX, Y = 44, 532, 260

def two(epoch, a, b, la="", lb="", note="", marks=(), frame=DIM, col=WHITE):
    img = Image.new("RGB", (N, N), BG); d = ImageDraw.Draw(img)
    cell_box(d, LX, Y, a, marks=[(p, c) for p, c in marks if p < 64], frame=frame)
    cell_box(d, RX, Y, b, marks=[(p - 64, c) for p, c in marks if p >= 64], frame=frame)
    text(d, (LX + 224, Y - 46), la, 34, (190, 190, 198)); text(d, (RX + 224, Y - 46), lb, 34, (190, 190, 198))
    text(d, (N // 2, 800), note, 44, col)
    stamp(img, epoch)
    return img

# ---------- clips ----------

def fine():
    """Arm A run 2 from epoch 30,000, every epoch: snapshots and events."""
    d = WORK / "fine"
    if not (d / "final.bin").exists():
        subprocess.run([BIN, "run", ON / "snap_0030000.bin", "--epochs", "30010", "--threads", "1", "--out", d, "--set", "output.snapshot_every=1",
                        "--set", "output.events_every=1", "--set", "output.metrics_every=1"], check=True, stderr=subprocess.DEVNULL)
    cells = {30000: snap(ON / "snap_0030000.bin")[1]}
    cells |= {e: snap(d / f"snap_{e:07}.bin")[1] for e in range(30001, 30011)}
    return cells, events(d / "events.bin")

def sim_clips():
    for tag, run in (("on", ON), ("off", OFF)):
        if not (WORK / tag / "final.bin").exists():
            subprocess.run([BIN, "run", run / "snap_0029000.bin", "--epochs", "29500", "--out", WORK / tag], check=True, stderr=subprocess.DEVNULL)
    jobs = [("01_disease_on_slow", "on", 3), ("01_disease_on_medium", "on", 10), ("01_disease_on_fast", "on", 40),
            ("02_no_disease_slow", "off", 3), ("02_no_disease_medium", "off", 10), ("02_no_disease_fast", "off", 40)]
    for name, tag, every in jobs:
        if wanted(name):
            subprocess.run([BIN, "video", WORK / tag / "final.bin", "--view", "genotype", "--every", str(every), "--epochs", str(29500 + 299 * every),
                            "--height", str(N), "--crf", "14", "--out", OUT / f"{name}.mp4"], check=True, stderr=subprocess.DEVNULL)
            print(OUT / f"{name}.mp4")

def one_cell():
    cells, ev = fine()
    m0, m1, m2 = cells[30000], cells[30001], cells[30002]
    # a cell that copies itself into an empty one at 30,000 and is killed by its twin at 30,001
    for a, b, steps, _, flow_b in ev[30000]:
        if flow_b != 2 or any(m0[b]) or not (same(m0[a], m1[b]) and same(m0[a], m1[a])) or not ops(m0[a]).startswith("[{.>]"):
            continue
        p = next(x + y - a for x, y, *_ in ev[30001] if a in (x, y))
        if same(m1[a], m1[p]) and not any(m2[a]) and not any(m2[p]) and ops(m1[p]) == ops(m1[a]):
            break
    log = collide(m0[a], m0[b])
    assert len(log) == steps, (len(log), steps)
    end = log[-1][5]
    assert sum(x != y for x, y in zip(end, m1[a] + m1[b])) <= 2, "replay differs from the engine by more than mutation"
    print(f"03: cell {a} copies into {b} in {steps} steps, dies with {p}")
    world = WORK / "world.png"
    subprocess.run([BIN, "render", ON / "snap_0030000.bin", world, "--view", "genotype"], check=True)
    world = Image.open(world).convert("RGB")  # 64 x 64 cells of 8 x 8 pixels
    for f in range(40):
        z = (f / 39) ** 1.5
        side = 512 * (8 / 512) ** z
        x, y = (1 - (side - 8) / 504) * (a % 64 * 8), (1 - (side - 8) / 504) * (a // 64 * 8)
        img = world.resize((N, N), Image.NEAREST, box=(x, y, x + side, y + side))
        ImageDraw.Draw(img).rectangle([0, 0, 125, 41], fill=BG)
        stamp(img, 30000)
        yield img
    for _ in range(25):
        yield two(30000, m0[a], m0[b], f"cell {a}", f"cell {b}: empty", "one program, one empty cell")
    for f in range(140):
        i = round((f + 1) / 140 * len(log)) - 1
        tape = log[i][5]
        mine = next(s for s in reversed(log[:i + 1]) if s[0] == 0)  # the copier's own pointer and heads
        marks = [(mine[1], (200, 200, 200)), (mine[2], READ), (mine[3], WRITE)]
        yield two(30000, tape[:64], tape[64:], f"cell {a}", f"cell {b}", f"step {i + 1} of {steps}", marks)
    for _ in range(20):
        yield two(30000, end[:64], end[64:], f"cell {a}", f"cell {b}", "it copied itself")
    for _ in range(45):
        yield two(30001, m1[a], m1[p], f"cell {a}", f"cell {p}", "next epoch: it meets its twin", frame=STRAY, col=STRAY)
    for _ in range(30):
        yield two(30002, m2[a], m2[p], f"cell {a}", f"cell {p}", "both die")

def identical_pair():
    cells, ev = fine()
    m0, m1 = cells[30000], cells[30001]
    top = Counter(canon(ops(c)) for c in m0 if any(c)).most_common(1)[0][0]
    a, b = next((a, b) for a, b, *_ in ev[30000] if ops(m0[a]) == ops(m0[b]) and canon(ops(m0[a])) == top and ops(m0[a]).startswith("[{.>]")
                and not any(m1[a]) and not any(m1[b]))
    s = ops(m0[a])
    print(f"04: cells {a} and {b}, program {s}")
    for f in range(150):
        dead = f >= 90
        shown = 0 if f < 18 else min(len(s), (f - 18) // 3 + 1)
        img = two(30001 if dead else 30000, (m1 if dead else m0)[a], (m1 if dead else m0)[b], f"cell {a}", f"cell {b}",
                  frame=STRAY if shown == len(s) and not dead else DIM)
        d = ImageDraw.Draw(img)
        if not dead:
            for row in range(2):
                for i, c in enumerate(s[:shown]):
                    text(d, (N / 2 + (i - (len(s) - 1) / 2) * 60, 800 + 64 * row), c, 56, LOOP if i < 5 or i >= len(s) - 5 else WHITE)
            if shown == len(s):
                text(d, (N // 2, 950), "same program", 48, STRAY)
        else:
            text(d, (N // 2, 830), "both die", 48, STRAY)
        yield img

LO, HI = 28000, 36000  # share chart window

def shares(run):
    """{epoch: {gid: share of live cells}} for every abundant genotype (>= 4 cells) in LO..HI."""
    live = {int(r["epoch"]): int(r["live"]) for r in csv.DictReader(open(run / "metrics.csv"))}
    out = {e: {} for e in live if LO <= e <= HI}
    for r in csv.DictReader(open(run / "abundant.csv")):
        e = int(r["epoch"])
        if e in out:
            out[e][int(r["gid"], 16)] = int(r["count"]) / live[e]
    return out

def panel(sh, w, h):
    """Stacked bands, one per program in order of first appearance; the grey top is every program below 4 cells."""
    xs = sorted(sh)
    peak, first = defaultdict(float), {}
    for e in xs:
        for g, v in sh[e].items():
            peak[g] = max(peak[g], v); first.setdefault(g, e)
    order = sorted(peak, key=lambda g: (first[g], -peak[g]))
    edges = np.cumsum([[sh[e].get(g, 0) for e in xs] for g in order], axis=0)  # band tops, per sample
    at = np.linspace(LO, HI, w)
    edges = np.array([np.interp(at, xs, row) for row in edges])
    img = np.full((h, w, 3), 45, np.uint8)
    pal = np.array([colour(g) for g in order], np.uint8)
    level = (np.arange(h)[::-1] + 0.5) / h
    for x in range(w):
        k = np.searchsorted(edges[:, x], level)
        img[k < len(order), x] = pal[k[k < len(order)]]
    return img

def share_chart():
    x0, w, h = 60, 904, 350
    tops = (("no disease", OFF, 130), ("identical pairs die, from epoch 30,000", ON, 580))
    base = Image.new("RGB", (N, N), BG); d = ImageDraw.Draw(base)
    text(d, (x0, 45), "share of living cells, one colour per program", 32, anchor="lm")
    panels = []
    for title, run, y in tops:
        text(d, (x0, y - 26), title, 32, (190, 190, 198), "lm")
        panels.append((Image.fromarray(panel(shares(run), w, h)), y))
        d.rectangle([x0 - 2, y - 2, x0 + w + 1, y + h + 1], outline=DIM, width=2)
    for e in range(LO, HI + 1, 2000):
        text(d, (x0 + (e - LO) / (HI - LO) * w, 955), f"{e:,}", 26, (190, 190, 198))
    text(d, (N // 2, 998), "epoch", 26, (190, 190, 198))
    start = x0 + (30000 - LO) / (HI - LO) * w
    for f in range(240):
        img = base.copy(); dr = ImageDraw.Draw(img)
        cut = min(w, round((f + 1) / 225 * w))
        for p, y in panels:
            img.paste(p.crop((0, 0, cut, h)), (x0, y))
        if x0 + cut > start:
            dr.line([start, 580, start, 930], fill=WHITE, width=4)
        if cut < w:
            for _, y in panels:
                dr.line([x0 + cut, y, x0 + cut, y + h], fill=WHITE, width=2)
        yield img

def winners():
    """The most common program at every snapshot after the disease starts, with its core: [(epoch, program, core,
    per instruction: is it in the core)]."""
    snaps = [p for p in sorted(ON.glob("snap_*.bin")) if int(p.stem[5:]) > 30000]
    out = subprocess.run([BIN, "profile", *snaps, "--top", "1"], capture_output=True, text=True, check=True).stdout
    keep = lambda s: "".join(c for c in s if c in OPS)
    rows = []
    for r in csv.DictReader(out.splitlines()):
        p, mask = keep(r["program"]), [k == c for c, k in zip(r["program"], r["core"]) if c in OPS]  # same 64 positions
        if r["core"]:
            rows.append((int(r["epoch"]), p, keep(r["core"]), mask) if p.startswith("[{.>]") else (int(r["epoch"]), p[::-1], keep(r["core"]), mask[::-1]))
    return rows

def align(a, b):
    """Two strings in shared columns (longest common subsequence): [(char or None, char or None)]."""
    L = np.zeros((len(a) + 1, len(b) + 1), int)
    for i in range(len(a) - 1, -1, -1):
        for j in range(len(b) - 1, -1, -1):
            L[i, j] = L[i + 1, j + 1] + 1 if a[i] == b[j] else max(L[i + 1, j], L[i, j + 1])
    i = j = 0; out = []
    while i < len(a) or j < len(b):
        if i < len(a) and j < len(b) and a[i] == b[j]: out.append((a[i], b[j])); i += 1; j += 1
        elif j == len(b) or (i < len(a) and L[i + 1, j] >= L[i, j + 1]): out.append((a[i], None)); i += 1
        else: out.append((None, b[j])); j += 1
    return out

def two_winners():
    ws = winners()
    pairs = [(sum(None in c for c in align(p, q)), e, f, p, q, c1, m1, m2) for i, (e, p, c1, m1) in enumerate(ws) for f, q, c2, m2 in ws[i + 1:] if canon(c1) == canon(c2) and canon(p) != canon(q)]
    _, e, f, p, q, core, m1, m2 = max(pairs)
    print(f"06: winner at {e}: {p}\n    winner at {f}: {q}\n    core of both: {core}")
    cols = align(p, q)
    px = min(62, 960 // len(cols))
    for t in range(240):
        img = Image.new("RGB", (N, N), BG); d = ImageDraw.Draw(img)
        text(d, (N // 2, 110), "two top programs, one copy loop", 46)
        for row, (epoch, prog, core_op) in enumerate(((e, p, m1), (f, q, m2))):
            if t < 30 * row:
                continue
            y, n = 330 + 260 * row, 0
            text(d, (N // 2, y - 80), f"most common program, epoch {epoch:,}", 32, (190, 190, 198))
            for x, c in enumerate(cols):
                if c[row] is None:
                    continue
                col = LOOP if core_op[n] and t >= 70 else STRAY if not core_op[n] and t >= 120 else WHITE
                text(d, (N / 2 + (x - (len(cols) - 1) / 2) * px, y), c[row], int(px * 1.25), col)
                n += 1
        if t >= 70: text(d, (N // 2, 800), "shared: copy once, then stop", 40, LOOP)
        if t >= 120: text(d, (N // 2, 870), "stray: it copies itself without these", 40, STRAY)
        yield img

if __name__ == "__main__":
    WORK.mkdir(parents=True, exist_ok=True)
    sim_clips()
    for name, gen in (("03_one_cell", one_cell), ("04_identical_pair", identical_pair),
                      ("05_share_chart", share_chart), ("06_two_winners", two_winners)):
        if wanted(name):
            film(name, gen())
