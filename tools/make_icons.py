"""Draw the app icon (a ruled manila ledger sheet on the steel shell colour) and write the
sizes Tauri bundles: PNGs, the Mac .icns, and an Icon Composer AppIcon.icon that macOS 26
uses so the icon is not shown inside a grey frame. Pure Python, no image library.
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


def sheet(x, y):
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
    return None


def colour(x, y):
    # macOS icon grid: an 824px body centred in 1024, corner radius about 185.
    if not rrect(x, y, 100, 100, 924, 924, 185):
        return None
    return sheet(x, y) or STEEL


def sheet_full(x, y):
    # The sheet alone, scaled from the 824 body to the whole canvas, which macOS 26 masks itself.
    return sheet(100 + x * 824 / N, 100 + y * 824 / N)


def render(colour=colour):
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


def rle(channel):
    out, i = bytearray(), 0
    while i < len(channel):
        run = 1
        while i + run < len(channel) and run < 130 and channel[i + run] == channel[i]:
            run += 1
        if run >= 3:
            out += bytes((0x80 + run - 3, channel[i]))
            i += run
            continue
        j = i
        while j < len(channel) and j - i < 128 and not (j + 2 < len(channel) and channel[j] == channel[j + 1] == channel[j + 2]):
            j += 1
        out += bytes((j - i - 1,)) + bytes(channel[i:j])
        i = j
    return bytes(out)


def argb(img):
    # 16 and 32 px entries as ARGB: PNG in icp4/icp5 shows scrambled inside an app (title bar, DMG).
    px = [p for row in img for p in row]
    return b"ARGB" + b"".join(rle([p[k] for p in px]) for k in (3, 0, 1, 2))


ICON_JSON = """{
  "fill" : {
    "solid" : "srgb:%.5f,%.5f,%.5f,1.00000"
  },
  "groups" : [
    {
      "layers" : [
        {
          "glass" : false,
          "image-name" : "sheet.png",
          "name" : "sheet"
        }
      ],
      "shadow" : {
        "kind" : "neutral",
        "opacity" : 0.5
      },
      "translucency" : {
        "enabled" : false,
        "value" : 0.5
      }
    }
  ],
  "supported-platforms" : {
    "squares" : "shared"
  }
}
""" % tuple(c / 255 for c in STEEL)


def main(out):
    out = Path(out)
    out.mkdir(parents=True, exist_ok=True)
    big = render()
    pngs = {s: png(shrink(big, s) if s != N else big) for s in (16, 32, 64, 128, 256, 512, 1024)}
    for name, s in (("32x32.png", 32), ("128x128.png", 128), ("128x128@2x.png", 256), ("icon.png", 512)):
        (out / name).write_bytes(pngs[s])
    data = {"ic04": argb(shrink(big, 16)), "ic05": argb(shrink(big, 32))}
    kinds = (("ic04", 16), ("ic05", 32), ("ic11", 32), ("ic12", 64), ("ic07", 128), ("ic13", 256),
             ("ic08", 256), ("ic14", 512), ("ic09", 512), ("ic10", 1024))
    blobs = [(k, data.get(k) or pngs[s]) for k, s in kinds]
    body = b"".join(k.encode() + struct.pack(">I", 8 + len(b)) + b for k, b in blobs)
    (out / "icon.icns").write_bytes(b"icns" + struct.pack(">I", 8 + len(body)) + body)
    icon = out / "AppIcon.icon"
    (icon / "Assets").mkdir(parents=True, exist_ok=True)
    (icon / "Assets" / "sheet.png").write_bytes(png(render(sheet_full)))
    (icon / "icon.json").write_text(ICON_JSON)


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "src-tauri/icons")
