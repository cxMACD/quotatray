"""Renders the QuotaTray app icon (ring gauge) as a 1024x1024 PNG without third-party deps."""
import math
import struct
import sys
import zlib

N = 1024
out = sys.argv[1]
c = (N - 1) / 2
outer, inner = N * 0.46, N * 0.30
bg_r = N * 0.5
frac = 0.68
track = (58, 62, 74)
arc_a, arc_b = (34, 197, 94), (109, 140, 255)

rows = []
for y in range(N):
    row = bytearray([0])
    for x in range(N):
        dx, dy = x - c, y - c
        r = math.hypot(dx, dy)
        # rounded-square dark tile
        q = max(abs(dx), abs(dy))
        tile = max(0.0, min(1.0, bg_r - 8 - q + 1)) if (abs(dx) < bg_r - 120 or abs(dy) < bg_r - 120 or math.hypot(abs(dx) - (bg_r - 120), abs(dy) - (bg_r - 120)) < 112) else 0.0
        if q > bg_r - 8:
            tile = 0.0
        rgb = (20, 23, 30)
        a = tile
        ring = max(0.0, min(1.0, outer - r)) * max(0.0, min(1.0, r - inner))
        if ring > 0:
            ang = (math.atan2(dx, -dy) / (2 * math.pi)) % 1.0
            if ang <= frac:
                t = ang / frac
                col = tuple(int(arc_a[i] + (arc_b[i] - arc_a[i]) * t) for i in range(3))
            else:
                col = track
            rgb = tuple(int(rgb[i] * (1 - ring) + col[i] * ring) for i in range(3))
            a = max(a, ring)
        row += bytes((*rgb, int(a * 255)))
    rows.append(bytes(row))

def chunk(tag, data):
    return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", N, N, 8, 6, 0, 0, 0))
png += chunk(b"IDAT", zlib.compress(b"".join(rows), 9)) + chunk(b"IEND", b"")
open(out, "wb").write(png)
print("wrote", out)
