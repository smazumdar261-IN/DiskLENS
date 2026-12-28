#!/usr/bin/env python3
"""Pixel probe for DiskLENS screenshots (needs Pillow).

  python3 probe.py shot.png X Y                      single pixel
  python3 probe.py shot.png X Y0 Y1 [step]           vertical colour profile at column X
  python3 probe.py shot.png --hline Y X0 X1 [limit]  largest jump between neighbouring pixels along a row
  python3 probe.py shot.png --vline X Y0 Y1 [limit]  ... along a column

--hline/--vline detect SEAMS: they print the biggest per-pixel step (max over R,G,B) and every step above
`limit` (default 8). A soft glow changes by 1-2 levels per pixel; a card edge or a clipped glow shows as a
jump. Exit code 1 if any step exceeds the limit, so it can be used in scripts.
"""
import sys
from PIL import Image

def px(im, x, y):
    return im.getpixel((x, y))

def hx(c):
    return "#%02x%02x%02x" % c

def steps(im, pts, limit):
    worst, bad = (0, None), []
    prev = px(im, *pts[0])
    for p in pts[1:]:
        cur = px(im, *p)
        d = max(abs(a - b) for a, b in zip(prev, cur))
        if d > worst[0]:
            worst = (d, p)
        if d > limit:
            bad.append((p, hx(prev), hx(cur), d))
        prev = cur
    return worst, bad

def main():
    im = Image.open(sys.argv[1]).convert("RGB")
    a = sys.argv[2:]
    if a and a[0] in ("--hline", "--vline"):
        if a[0] == "--hline":
            y, x0, x1 = map(int, a[1:4]); pts = [(x, y) for x in range(x0, x1 + 1)]
        else:
            x, y0, y1 = map(int, a[1:4]); pts = [(x, y) for y in range(y0, y1 + 1)]
        limit = int(a[4]) if len(a) > 4 else 8
        worst, bad = steps(im, pts, limit)
        print(f"max step {worst[0]} at {worst[1]}; {len(bad)} step(s) above {limit}")
        for p, c0, c1, d in bad[:20]:
            print(f"  at {p}: {c0} -> {c1}  (Δ{d})")
        sys.exit(1 if bad else 0)
    x = int(a[0])
    if len(a) == 2:
        print(hx(px(im, x, int(a[1])))); return
    y0, y1 = int(a[1]), int(a[2]); step = int(a[3]) if len(a) > 3 else 4
    for y in range(y0, y1 + 1, step):
        print(f"y={y:4d}  {hx(px(im, x, y))}")

main()
