#!/usr/bin/env python3
"""Count detected copies into the first vs the second cell of each collision, per recorded epoch.

usage: scripts/first_mover.py runs/<run>/events.bin   (record with --set output.events_every=N)
Layout of events.bin: see Universe::write_events.
"""
import struct, sys

d = open(sys.argv[1], "rb").read()
o = 0
print("epoch  collisions  copies_into_first  copies_into_second  both_ways")
while o < len(d):
    _, ep, nc, nm, nd = struct.unpack_from("<4sQIII", d, o)
    o += 24
    flows = [(d[o + 32 * i + 28], d[o + 32 * i + 29]) for i in range(nc)]
    o += 32 * nc + 4 * (nm + nd)
    a = sum(fa == 2 for fa, _ in flows)
    b = sum(fb == 2 for _, fb in flows)
    both = sum(fa == 2 and fb == 2 for fa, fb in flows)
    print(f"{ep:>5}  {nc:>10}  {a:>17}  {b:>18}  {both:>9}")
