#!/usr/bin/env python3
"""Share of cells whose program contains an instruction motif, per snapshot (BFF encodings only).

usage: scripts/motif.py MOTIF snap_*.bin
A cell's program is its instruction bytes in order (data removed); the motif also matches reversed.
Only cells with at least 9 instructions (the `live` threshold for 64-byte BFF cells) count.
Snapshot layout: see Universe::save.
"""
import re, struct, sys

OPS = set(b"<>{}-+.,[]")
motif = sys.argv[1]
for path in sys.argv[2:]:
    d = open(path, "rb").read()
    n = struct.unpack_from("<Q", d, 8)[0]
    cfg = d[16:16 + n].decode()
    o = 16 + n
    epoch = struct.unpack_from("<Q", d, o)[0]
    mlen = struct.unpack_from("<Q", d, o + 16)[0]
    mem = d[o + 24:o + 24 + mlen]
    l = int(re.search(r"cell_len = (\d+)", cfg).group(1))
    live = hits = 0
    for i in range(0, mlen, l):
        prog = bytes(b for b in mem[i:i + l] if b in OPS).decode()
        if len(prog) >= 9:
            live += 1
            hits += motif in prog or motif in prog[::-1]
    print(f"epoch {epoch:>6}  live {live:>5}  with {motif!r}: {hits:>5} ({hits / max(live, 1):.1%})")
