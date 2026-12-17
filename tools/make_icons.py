"""Render the app icon (tools/icon/art.js) and write the sizes Tauri bundles: PNGs, the Mac
.icns, and an Icon Composer AppIcon.icon that macOS 26 uses so the icon is not shown inside a
grey frame. 16 and 32 pt get the flat art; 128 pt and up get the brass art.

Needs a headless Chromium to draw the SVG: $CHROME, or Playwright's chrome-headless-shell.
Run: python3 tools/make_icons.py src-tauri/icons"""
import glob
import os
import struct
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path

STEEL = (0x2F, 0x3B, 0x36)
RENDER = Path(__file__).resolve().parent / "icon" / "render.html"


def chrome():
    found = [os.environ.get("CHROME", "")] + sorted(glob.glob(os.path.expanduser(
        "~/.cache/ms-playwright/chromium_headless_shell-*/*/chrome-headless-shell")), reverse=True)
    for c in found:
        if c and os.access(c, os.X_OK):
            return c
    sys.exit("No headless Chromium: set CHROME to a chrome or chrome-headless-shell binary.")


def render(variant, size):
    """PNG bytes of render.html#variant, size x size, transparent background."""
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp) / "shot.png"
        subprocess.run([chrome(), "--headless", "--hide-scrollbars", "--allow-file-access-from-files",
                        "--default-background-color=00000000", "--force-device-scale-factor=1",
                        "--virtual-time-budget=3000", f"--window-size={size},{size}",
                        f"--screenshot={out}", f"{RENDER.as_uri()}#{variant}"],
                       check=True, capture_output=True)
        return out.read_bytes()


def unpng(data):
    """Rows of RGBA tuples from an 8-bit RGBA, non-interlaced PNG (what Chromium writes)."""
    w, h, depth, ctype = struct.unpack(">IIBB", data[16:26])
    assert (depth, ctype) == (8, 6), "expected 8-bit RGBA"
    idat, i = b"", 8
    while i < len(data):
        n, t = struct.unpack(">I4s", data[i:i + 8])
        if t == b"IDAT":
            idat += data[i + 8:i + 8 + n]
        i += 12 + n
    raw, stride, prev, rows = zlib.decompress(idat), w * 4, bytearray(w * 4), []
    for y in range(h):
        f, line = raw[y * (stride + 1)], bytearray(raw[y * (stride + 1) + 1:(y + 1) * (stride + 1)])
        for x in range(stride):
            a = line[x - 4] if x >= 4 else 0
            b, c = prev[x], prev[x - 4] if x >= 4 else 0
            if f == 1: line[x] = (line[x] + a) & 255
            elif f == 2: line[x] = (line[x] + b) & 255
            elif f == 3: line[x] = (line[x] + (a + b) // 2) & 255
            elif f == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                line[x] = (line[x] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 255
        rows.append([tuple(line[x:x + 4]) for x in range(0, stride, 4)])
        prev = line
    return rows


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
          "image-name" : "art.png",
          "name" : "art"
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
    pngs = {s: render("flat" if s <= 64 else "brass", s) for s in (16, 32, 64, 128, 256, 512, 1024)}
    for name, s in (("32x32.png", 32), ("128x128.png", 128), ("128x128@2x.png", 256), ("icon.png", 512)):
        (out / name).write_bytes(pngs[s])
    data = {"ic04": argb(unpng(pngs[16])), "ic05": argb(unpng(pngs[32]))}
    # ic11 and ic12 are 16 and 32 pt at 2x, so they take the flat art too.
    kinds = (("ic04", 16), ("ic05", 32), ("ic11", 32), ("ic12", 64), ("ic07", 128), ("ic13", 256),
             ("ic08", 256), ("ic14", 512), ("ic09", 512), ("ic10", 1024))
    blobs = [(k, data.get(k) or pngs[s]) for k, s in kinds]
    body = b"".join(k.encode() + struct.pack(">I", 8 + len(b)) + b for k, b in blobs)
    (out / "icon.icns").write_bytes(b"icns" + struct.pack(">I", 8 + len(body)) + body)
    icon = out / "AppIcon.icon"
    (icon / "Assets").mkdir(parents=True, exist_ok=True)
    (icon / "Assets" / "sheet.png").unlink(missing_ok=True)
    (icon / "Assets" / "art.png").write_bytes(render("brass-layer", 1024))
    (icon / "icon.json").write_text(ICON_JSON)


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "src-tauri/icons")
