# /// script
# dependencies = ["pillow", "numpy"]
# ///
"""Clips for Experiment 13 (RESEARCH.md), from runs/answer.

usage: uv run scripts/day7_clips.py BIN [NAME...]      (BIN: the binary named in runs/net/BIN; NAME: e.g. 01 05)
Writes runs/day7_clips/*.mp4, 30 fps, H.264, at the sizes the video editor uses: full 1080x1920, split (top half) 1080x960, tile 1080x864.
Full clips keep everything above y = 1,350, where the captions start. Pictures are read from runs/day7_clips/pics.
The simulation parts reuse scripts/day4_clips.py, day5_clips.py and day6_clips.py. Everything on screen is simulation data or a credited picture.
"""
import subprocess
from collections import Counter
from functools import lru_cache
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFont
import answer as an
import day4_clips as d4
import day5_clips as d5
import day6_clips as d6
import method_disease as md
import net_disease as nd

OUT = Path("runs/day7_clips"); WORK = OUT / "work"
d4.OUT = d5.OUT = d6.OUT = OUT; d5.WORK = d6.WORK = WORK  # importing them points these at days 4 to 6
FPS, FULL, SPLIT, TILE = 30, (1080, 1920), (1080, 960), (1080, 864)
BLUE, GOLD, PINK, YELLOW, WHITE, GREY, INK, DEBRIS = (70, 145, 255), (255, 200, 40), (255, 77, 128), (255, 236, 120), (255, 255, 255), (170, 170, 178), (16, 18, 28), (58, 58, 66)
CLASS = {"mirrored": 1, "forward": 2, "other": 3, "none": 3}
PALETTE = np.array([(0, 0, 0), BLUE, GOLD, DEBRIS], np.uint8)
SHOWN = 6  # the world of the duel and the close-ups, by the rule in runs/answer/CRITERION.md: the median effect in test 2

# ---------- drawing ----------

@lru_cache(None)
def font(size):
    return ImageFont.truetype("/System/Library/Fonts/Supplemental/Arial Black.ttf", size)

def text(d, xy, s, size, fill=WHITE, anchor="mm"):
    d.text(xy, s, font=font(size), fill=fill, anchor=anchor)

def panel(img, box, r=30, alpha=0.86):
    m = Image.new("L", img.size, 0)
    ImageDraw.Draw(m).rounded_rectangle(box, r, fill=round(255 * alpha))
    img.paste((0, 0, 0), (0, 0), m)

def clock(dur):
    return ((k, k / FPS) for k in range(round(dur * FPS)))

ease = lambda p: (lambda x: x * x * (3 - 2 * x))(min(1, max(0, p)))

def pop(t, t0, d=0.18):
    """0 before t0, then grows to 1 with a small overshoot."""
    x = min(1, max(0, (t - t0) / d))
    return 0 if x == 0 else 1 + 2.2 * (x - 1) ** 3 + 1.2 * (x - 1) ** 2

def stamp(img, s, cx, cy, size, col, scale, tilt=3):
    """A label in a box, stuck on at a slight angle."""
    if scale <= 0:
        return
    w = round(font(size).getlength(s)) + 90
    st = Image.new("RGBA", (w, size + 100), (0, 0, 0, 0)); d = ImageDraw.Draw(st)
    d.rounded_rectangle((6, 6, w - 7, size + 93), 28, fill=(10, 12, 18, 240), outline=col, width=12)
    text(d, (w // 2, size // 2 + 48), s, size, col)
    st = st.rotate(tilt, expand=True, resample=Image.BICUBIC)
    st = st.resize((max(1, round(st.width * scale)), max(1, round(st.height * scale))), Image.LANCZOS)
    img.paste(st, (round(cx - st.width / 2), round(cy - st.height / 2)), st)

def film(name, size, frames):
    p = OUT / f"{name}.mp4"
    ff = subprocess.Popen(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{size[0]}x{size[1]}", "-r", str(FPS), "-i", "-",
                           "-c:v", "libx264", "-crf", "14", "-preset", "fast", "-pix_fmt", "yuv420p", "-movflags", "+faststart", p], stdin=subprocess.PIPE)
    k = 0
    for img in frames:
        assert img.size == size, (name, img.size)
        ff.stdin.write(img.tobytes()); k += 1
    ff.stdin.close()
    assert ff.wait() == 0
    print(f"{p}: {size[0]}x{size[1]}, {k / FPS:.1f} s", flush=True)

# ---------- worlds ----------

def _classes(job):
    d, e = job
    return np.array([CLASS[nd.net_of(c)] if any(c) else 0 for c in md.cells_of(Path(d) / f"snap_{e:07}.bin")], np.uint8).reshape(64, 64)

def boards(dirs, epochs):
    """{(world, epoch): 64x64 classes}, checked against the engine's own counts."""
    jobs = [(str(d), e) for d in dirs for e in epochs]
    got = dict(zip(jobs, an.pool(_classes, jobs)))
    for d in dirs:
        m = {int(r["epoch"]): r for r in md.rows(d)}
        for e in epochs:
            b = got[str(d), e]
            assert ((b == 1).sum(), (b == 2).sum()) == (int(m[e]["net_mirrored"]), int(m[e]["net_forward"])), "drawn classes differ from the engine's"
    return {(k, e): got[str(d), e] for k, d in enumerate(dirs) for e in epochs}

R = lambda: [an.OUT / "R" / n for n in an.WORLDS]

@lru_cache(None)
def arrival():
    """The first 100 epochs after the rivals arrive, every 2 epochs: arm R again, so the same history."""
    dirs = [WORK / "arrival" / n for n in an.WORLDS]
    an.batches([(an.OUT / "R" / f"start_{k}.bin", d, "--epochs", 30200, "--set", "output.snapshot_every=2", "--set", "output.metrics_every=2") for k, d in enumerate(dirs)])
    for k, d in enumerate(dirs):
        (d / "snap_0030100.bin").write_bytes((an.OUT / "R" / f"start_{k}.bin").read_bytes())
        a, b = ({r["epoch"]: r["hash"] for r in md.rows(x)}["30200"] for x in (d, an.OUT / "R" / an.WORLDS[k]))
        assert a == b, "not the same history"
    return dirs

def draw(cells, size):
    a = np.repeat(np.repeat(PALETTE[cells], size, 0), size, 1)
    a[::size] = 0; a[:, ::size] = 0
    return Image.fromarray(a)

def eight(cells, title, sub, plates, sub_col=GREY, dead=()):
    """Eight worlds, two columns of four, a number on each."""
    img = Image.new("RGB", FULL, (0, 0, 0)); d = ImageDraw.Draw(img)
    text(d, (540, 150), title, 62); text(d, (540, 225), sub, 48, sub_col)
    for k, c in enumerate(cells):
        x, y = 34 + 512 * (k % 2), 280 + 270 * (k // 2)
        b = draw(c[:32], 8).crop((0, 0, 500, 256))  # the top half of the world, wide: any part is a fair sample
        img.paste(Image.blend(Image.new("RGB", b.size), b, 0.25) if k in dead else b, (x, y))
        s, col = plates[k]
        w = font(74).getlength(s) / 2 + 34
        panel(img, (x + 250 - w, y + 74, x + 250 + w, y + 182), r=24)
        text(ImageDraw.Draw(img), (x + 250, y + 124), s, 74, col)
    return img

def hook():
    """One world, close up: the rivals spread, 2 steps per board."""
    b = boards([arrival()[SHOWN]], range(30100, 30161, 2))
    for k, t in clock(3.6):
        e = 30106 + 2 * int(np.clip(t / 2.4 * 22, 0, 22))
        img = draw(b[0, e][:, 14:50], 30)
        for y, s, col in ((1000, "THIS KIND EVOLVED", BLUE), (1140, "CLAUDE WROTE THIS ONE", GOLD)):
            panel(img, (70, y - 58, 1010, y + 58)); d = ImageDraw.Draw(img)
            d.rectangle((104, y - 24, 152, y + 24), fill=col); text(d, (180, y - 2), s, 54, col, "lm")
        yield img

def took_over():
    """All eight, 100 steps: the share of programs that copy forwards, among those that copy either way."""
    es = range(30100, 30201, 4)
    b = boards(arrival(), es)
    share = lambda c: (c == 2).sum() / ((c == 1).sum() + (c == 2).sum())
    assert min(share(b[k, 30200]) for k in range(8)) > 0.5
    print("05: Claude's share after 100 steps", [f"{share(b[k, 30200]):.0%}" for k in range(8)])
    for k, t in clock(3.6):
        e = 30100 + 4 * int(np.clip((t - 0.3) / 1.9 * 25, 0, 25))
        yield eight([b[w, e] for w in range(8)], "CLAUDE'S SHARE", f"{e - 30100} STEPS LATER", [(f"{share(b[w, e]):.0%}", GOLD) for w in range(8)], WHITE)

def fate():
    """All eight to the end, 1,000 epochs per board: the old kind's share."""
    es = range(31000, 50001, 1000)
    b = boards(R(), es)
    share = lambda c: (c == 1).sum() / ((c == 1).sum() + (c == 2).sum())
    end = [share(b[k, 50000]) for k in range(8)]
    gone = [k for k in range(8) if (b[k, 50000] == 1).sum() == 0]
    print("07: the old kind's share at the end", [f"{x:.0%}" for x in end], "gone in", gone)
    for k, t in clock(4.6):
        i = int(np.clip((t - 0.3) / 2.6 * 19, 0, 19)); e = 31000 + 1000 * i
        dead = [w for w in gone if not any((b[w, x] == 1).sum() >= 40 for x in es if x >= e)]
        yield eight([b[w, e] for w in range(8)], "THE OLD KIND'S SHARE", f"{e - 30100:,} STEPS LATER" if e < 50000 else "BY THE END",
                    [("GONE", PINK) if w in dead else (f"{share(b[w, e]):.0%}", BLUE if share(b[w, e]) > 0.5 else WHITE) for w in range(8)], WHITE, dead)

# ---------- one program, one meeting ----------

@lru_cache(None)
def pair(when):
    """The commonest program of each kind in the shown world: before any meeting (with the rival as written), or at 50,000."""
    top = lambda v: Counter(v).most_common(1)[0][0]
    if when == "early":
        return nd.FORWARD["short"], top(an.kinds(an.OUT / "worlds" / an.WORLDS[SHOWN] / "final.bin")["mirrored"])
    late = an.kinds(an.at("R", SHOWN, 50000))
    return top(late["forward"]), top(late["mirrored"])

LOOPS = (__import__("re").compile(rb"\[[^][]*\.[^][]*\]"),)
def copier(cell):
    """The bytes of the first copy loop and, for a program that reads the same both ways, of its mirror image."""
    from_front = d5.loops(cell)
    if from_front:
        return from_front
    m = LOOPS[0].search(cell)
    return set(range(m.start(), m.end())) if m else set()

@lru_cache(None)
def meeting(when):
    """The meeting, step by step: (tape, owner of every byte), the rival's cell first. Checked: same winner in both orders."""
    a, b = pair(when)
    want = "forward" if when == "early" else "mirrored"
    log = d6.owners(a, b, 8192)
    for t in (log[-1][0], d6.owners(b, a, 8192)[-1][0]):
        assert nd.net_of(t[:64]) == nd.net_of(t[64:]) == want, when
    settled = next(i for i in range(len(log)) if len(set(log[i][1])) == 1) if when == "late" else len(log) - 1
    print(f"duel {when}: {md.ops(a)} against {md.ops(b)}, loop of the old kind at byte {nd.LOOP.search(b).start()}, settled at step {settled} of {len(log)}, both cells {want}")
    return log, settled

def cellbar(d, y, h, tape, own, flash=()):
    """64 bytes as a bar: colour = whose byte it is, bright = instruction, yellow top = the old kind's copy loop."""
    X = lambda b: 60 + 15 * b
    for b in range(64):
        col = (GOLD, BLUE)[own[b]]
        if chr(tape[b]) not in md.OPS:
            col = tuple(v // 3 for v in col)
        d.rectangle((X(b), y, X(b) + 12, y + h), fill=WHITE if b in flash else col)

def duel_rows(img, y0, when, i, h=150, gap=110):
    log, settled = meeting(when)
    i = min(i, len(log) - 1)
    tape, own = log[i]
    before = log[max(0, i - 6)][1]
    d = ImageDraw.Draw(img)
    for half, s, col in ((1, "OLD KIND", BLUE), (0, "CLAUDE'S", GOLD)):
        y = y0 + (0 if half else h + gap)
        text(d, (60, y - 38), s, 50, col, "lm")
        t, o = tape[64 * half:64 * half + 64], own[64 * half:64 * half + 64]
        cellbar(d, y, h, t, o, [b for b in range(64) if o[b] != before[64 * half + b]])
        if half:
            first = nd.LOOP.search(pair(when)[1]).start()  # the loop that runs first; the second is its mirror image
            keep = [b for b in copier(pair(when)[1]) if first <= b < first + 5 and o[b] == 1]
            for b in keep:
                d.rectangle((60 + 15 * b, y + h + 8, 60 + 15 * b + 12, y + h + 22), fill=YELLOW)
            if keep:
                text(d, (1020, y - 38), "COPY PART", 34, YELLOW, "rm")
    return settled

VERDICT = {"early": ("CLAUDE'S TAKES BOTH", GOLD), "late": ("OLD KIND TAKES BOTH", BLUE)}

def duel(when):
    """Full screen, one meeting from first to last step."""
    log, settled = meeting(when)
    for k, t in clock(4.4):
        i = round(np.clip((t - 0.35) / 2.5, 0, 1) * settled)
        img = Image.new("RGB", FULL, INK); d = ImageDraw.Draw(img)
        text(d, (540, 200), "EARLY ON" if when == "early" else "AT THE END", 110)
        text(d, (540, 305), f"ONE MEETING · INSTRUCTION {i}", 44, GREY)
        duel_rows(img, 520, when, i, 210, 130)
        stamp(img, VERDICT[when][0], 540, 1210, 66, VERDICT[when][1], pop(t, 3.0))
        yield img

def duel_both():
    """The payoff: the two meetings at the same speed, one above the other."""
    ends = [meeting(w)[1] for w in ("early", "late")]
    for k, t in clock(6.0):
        i = round(np.clip((t - 0.4) / 3.4, 0, 1) * max(ends))
        img = Image.new("RGB", FULL, INK)
        for y, when, s in ((120, "early", "EARLY ON"), (775, "late", "AT THE END")):
            d = ImageDraw.Draw(img)
            text(d, (60, y), s, 76, WHITE, "lm"); text(d, (1020, y + 6), f"INSTRUCTION {min(i, ends[when == 'late'])}", 38, GREY, "rm")
            duel_rows(img, y + 120, when, i, 115, 90)
            at = 0.4 + 3.4 * ends[when == "late"] / max(ends) + 0.1
            stamp(img, VERDICT[when][0], 540, y + 498, 44, VERDICT[when][1], pop(t, at), 2)
        yield img

def moved():
    """Inside the shown world's commonest old-kind program: where the copy part sat, and where it sits at the end."""
    a, b = (nd.LOOP.search(pair(w)[1]).start() for w in ("early", "late"))
    la, lb = sorted(copier(pair("early")[1])), sorted(copier(pair("late")[1]))
    print("09: copy loop bytes before", la, "after", lb)
    la, lb = (la, lb) if len(la) == len(lb) else (la[:5] + la[-5:], lb[:5] + lb[-5:])
    for k, t in clock(3.0):
        p = ease((t - 0.7) / 0.8)
        img = Image.new("RGB", SPLIT, INK); d = ImageDraw.Draw(img)
        text(d, (540, 130), "INSIDE ONE PROGRAM", 58, GREY)
        d.rounded_rectangle((44, 300, 1032, 520), 18, outline=(90, 94, 110), width=4)
        for i in range(64):
            d.rectangle((60 + 15 * i, 316, 72 + 15 * i, 504), fill=(30, 48, 84))
        for x, y in zip(la, lb):
            v = x + (y - x) * p
            d.rectangle((60 + 15 * v, 316, 72 + 15 * v, 504), fill=YELLOW)
        text(d, (540, 620), "THE PART THAT COPIES", 60, YELLOW)
        text(d, (540, 730), f"BYTE {round(a + (b - a) * p)} OF 64", 76)
        yield img

# ---------- counts ----------

def dots(d, y, on, n, col, r=44):
    for i in range(n):
        x = 540 + (i - (n - 1) / 2) * (2 * r + 26)
        d.ellipse((x - r, y - r, x + r, y + r), fill=col if i < on else (44, 48, 66))

@lru_cache(None)
def alone():
    """How many rivals-only worlds ended up doubled, and the commonest doubled program of the shown world."""
    n, code = 0, None
    for k in range(8):
        f = an.kinds(an.at("S", k, 50000))["forward"]
        n += sum(map(an.is_doubled, f)) > len(f) / 2
        if k == SHOWN:
            code = Counter(c for c in f if an.is_doubled(c)).most_common(1)[0][0]
    return n, code

def two_in_one():
    """What the rivals became in worlds of their own: the same half-length program twice."""
    n, code = alone()
    one = nd.FORWARD["short"]
    print("14: doubled in", n, "of 8;", md.ops(one), "->", md.ops(code))
    for k, t in clock(3.4):
        img = Image.new("RGB", SPLIT, INK); d = ImageDraw.Draw(img)
        text(d, (540, 95), "LEFT ALONE", 72, GOLD)
        for y, cell, s, show in ((240, one, "WHAT CLAUDE WROTE", 1), (520, code, "WHAT IT BECAME", ease((t - 0.8) / 0.3))):
            if show <= 0:
                continue
            text(d, (60, y - 40), s, 44, GREY, "lm")
            for b in range(64):
                col = GOLD if chr(cell[b]) in md.OPS else tuple(v // 4 for v in GOLD)
                if y == 520 and b >= 32:
                    col = PINK if chr(cell[b]) in md.OPS else tuple(v // 4 for v in PINK)
                d.rectangle((60 + 15 * b, y, 72 + 15 * b, y + 130), fill=tuple(int(v * show) for v in col))
        if t > 1.3:
            text(d, (300, 700), "ONE", 60, GOLD); text(d, (780, 700), "TWO", 60, PINK)
            text(d, (540, 830), f"IN {n} OF 8 WORLDS", 66)
        yield img

def turtle():
    """The whole drawing on its own white: a crop of it does not read as a turtle."""
    src = Image.open(OUT / "pics" / "turtle.jpg").convert("RGB")
    src = src.resize((round(src.width * 690 / src.height), 690), Image.LANCZOS)
    for k, t in clock(2.4):
        z = 0.94 + 0.06 * t / 2.4
        im = src.resize((round(src.width * z), round(690 * z)), Image.LANCZOS)
        img = Image.new("RGB", TILE, src.getpixel((4, 4)))
        img.paste(im, ((1080 - im.width) // 2, 20 + (690 - im.height) // 2))
        panel(img, (0, 724, 1080, 864), r=0, alpha=1)
        text(ImageDraw.Draw(img), (540, 792), "EVERYTHING PULLED IN", 64)
        yield img

def two_kinds():
    """The commonest evolved program of the shown world at 30,100 and the one Claude wrote."""
    a, b = pair("early")
    for k, t in clock(3.0):
        img = Image.new("RGB", SPLIT, INK); d = ImageDraw.Draw(img)
        for y, cell, s, col, t0 in ((170, b, "THIS ONE EVOLVED", BLUE, -1), (570, a, "CLAUDE WROTE THIS ONE", GOLD, 0.9)):
            p = ease((t - t0) / 0.25)
            if p <= 0:
                continue
            text(d, (60, y - 60), s, 60, tuple(int(v * p) for v in col), "lm")
            for i in range(64):
                on = chr(cell[i]) in md.OPS
                d.rectangle((60 + 15 * i, y, 72 + 15 * i, y + 180), fill=tuple(int(v * p / (1 if on else 4)) for v in col))
        yield img

def same_kind():
    """The law: two programs whose copies come out the same way round meet, and both die."""
    a = pair("early")[1]
    for k, t in clock(2.6):
        img = Image.new("RGB", SPLIT, INK); d = ImageDraw.Draw(img)
        gone = t > 1.2
        text(d, (540, 130), "BOTH DIE" if gone else "SAME KIND MEETS", 92 if gone else 74, PINK if gone else BLUE)
        gap = 200 * (1 - ease(t / 0.8))
        for y in (270, 540 + gap / 2):
            for i in range(64):
                on = chr(a[i]) in md.OPS
                box = (60 + 15 * i, y, 72 + 15 * i, y + 230)
                d.rectangle(box, fill=(30, 32, 42) if gone else tuple(int(v / (1 if on else 4)) for v in BLUE))
        yield img

def answer():
    """Test 2: worlds where the evolved rivals passed, and the bar set beforehand."""
    log = (an.OUT / "test2.log").read_text()
    n = int(log.split("Test 2: ")[1].split(" of ")[0])
    for k, t in clock(3.0):
        img = Image.new("RGB", SPLIT, INK); d = ImageDraw.Draw(img)
        text(d, (540, 150), "DID CLAUDE'S", 74, GOLD); text(d, (540, 250), "FIND AN ANSWER?", 74, GOLD)
        dots(d, 440, min(n, int(max(0, t - 0.5) / 0.2)), 8, GOLD)
        if t > 1.2:
            text(d, (540, 610), f"{n} OF 8 WORLDS", 84)
        if t > 1.6:
            text(d, (540, 730), "NEEDED 6", 64, PINK)
        yield img

# ---------- pictures ----------

def picture(name, size, dur, cx=0.5, cy=0.5, part=0.94, label=None, grow=0.1, col=WHITE):
    """A slow push into a picture, with an optional label along the bottom."""
    src = Image.open(OUT / "pics" / name).convert("RGB")
    s = min(src.width / size[0], src.height / size[1]) * part
    for k, t in clock(dur):
        z = s * (1 - grow * t / dur)
        w, h = size[0] * z, size[1] * z
        x, y = min(max(0, cx * src.width - w / 2), src.width - w), min(max(0, cy * src.height - h / 2), src.height - h)
        img = src.resize(size, Image.LANCZOS, box=(x, y, x + w, y + h))
        if label:
            panel(img, (0, size[1] - 190, size[0], size[1] - 60), r=0, alpha=0.8)
            text(ImageDraw.Draw(img), (540, size[1] - 127), label, 64, col)
        yield img

CLIPS = {
    "01_hook": (FULL, hook),
    "02_boxing": (SPLIT, lambda: picture("sharkeys.jpg", SPLIT, 2.4, 0.5, 0.42, 0.8)),
    "03_goldfish": (TILE, lambda: picture("goldfish.jpg", TILE, 2.4, 0.5, 0.74, 0.5)),
    "04_two_kinds": (SPLIT, two_kinds),
    "16_same_kind": (SPLIT, same_kind),
    "05_took_over": (FULL, took_over),
    "06_dodo": (SPLIT, lambda: picture("dodo.jpg", SPLIT, 3.0, 0.42, 0.33, 0.88, "WIPED OUT IN 3 OF 8", col=PINK)),
    "07_fate": (FULL, fate),
    "08_turtle": (TILE, turtle),
    "09_moved": (SPLIT, moved),
    "10_duel_early": (FULL, lambda: duel("early")),
    "11_duel_late": (FULL, lambda: duel("late")),
    "12_duel_both": (FULL, duel_both),
    "13_answer": (SPLIT, answer),
    "14_two_in_one": (SPLIT, two_in_one),
    "15_hourglass": (TILE, lambda: picture("hourglass.jpg", TILE, 2.4, 0.42, 0.55, 0.62)),
}

if __name__ == "__main__":
    WORK.mkdir(parents=True, exist_ok=True)
    for name, (size, gen) in CLIPS.items():
        if d4.wanted(name):
            film(name, size, gen())
