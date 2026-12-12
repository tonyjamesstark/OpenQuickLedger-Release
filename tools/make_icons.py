"""Draw the app icon (a ruled manila ledger sheet on the steel shell colour) and write the
sizes Tauri bundles, including the Mac .icns. Pure Python, no image library.
Run: python3 tools/make_icons.py src-tauri/icons"""
import struct
import sys
import zlib
from pathlib import Path

STEEL, MANILA, EDGE, RULE, GREEN, RED = (0x2F, 0x3B, 0x36), (0xEC, 0xDB, 0xA9), (0xD2, 0xBD, 0x7F), (0xB6, 0xA7, 0x76), (0x3F, 0x9A, 0x63), (0xC2, 0x36, 0x2B)
N = 1024


def rrect(x, y, x0, y0, x1, y1, r):
    if not (x0 <= x <= x1 and y0 <= y <= y1):
        return False
    cx = min(max(x, x0 + r), x1 - r)
    cy = min(max(y, y0 + r), y1 - r)
    return (x - cx) ** 2 + (y - cy) ** 2 <= r * r


def colour(x, y):
    # macOS icon grid: an 824px body centred in 1024, corner radius about 185.
    if not rrect(x, y, 100, 100, 924, 924, 185):
        return None
    if rrect(x, y, 250, 196, 340, 300, 18):
        return GREEN
    if rrect(x, y, 250, 250, 774, 834, 28):
        if x < 262 or x > 762 or y > 822:
            return EDGE
        if 330 <= x <= 344:
            return RED
        for ly in range(400, 800, 80):
            if ly <= y <= ly + 10 and 290 <= x <= 734:
                return RULE
        return MANILA
    return STEEL


def render():
    ss = ((0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75))
    img = []
    for y in range(N):
        row = []
        for x in range(N):
            acc, a = [0, 0, 0], 0
            for dx, dy in ss:
                c = colour(x + dx, y + dy)
                if c:
                    a += 1
                    for i in range(3):
                        acc[i] += c[i]
            row.append((tuple(v // a for v in acc) if a else (0, 0, 0)) + (a * 255 // 4,))
        img.append(row)
    return img


def shrink(img, size):
    f = N // size
    out = []
    for y in range(size):
        row = []
        for x in range(size):
            px = [img[y * f + j][x * f + i] for j in range(f) for i in range(f)]
            a = sum(p[3] for p in px)
            rgb = tuple(sum(p[k] * p[3] for p in px) // a if a else 0 for k in range(3))
            row.append(rgb + (a // len(px),))
        out.append(row)
    return out


def png(img):
    raw = b"".join(b"\0" + bytes(v for p in row for v in p) for row in img)
    chunk = lambda t, d: struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
    h = len(img)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", h, h, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def main(out):
    out = Path(out)
    out.mkdir(parents=True, exist_ok=True)
    big = render()
    pngs = {s: png(shrink(big, s) if s != N else big) for s in (16, 32, 64, 128, 256, 512, 1024)}
    for name, s in (("32x32.png", 32), ("128x128.png", 128), ("128x128@2x.png", 256), ("icon.png", 512)):
        (out / name).write_bytes(pngs[s])
    kinds = (("icp4", 16), ("icp5", 32), ("ic11", 32), ("ic12", 64), ("ic07", 128), ("ic13", 256),
             ("ic08", 256), ("ic14", 512), ("ic09", 512), ("ic10", 1024))
    body = b"".join(k.encode() + struct.pack(">I", 8 + len(pngs[s])) + pngs[s] for k, s in kinds)
    (out / "icon.icns").write_bytes(b"icns" + struct.pack(">I", 8 + len(body)) + body)


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "src-tauri/icons")
