"""Check that a built .app runs natively on Apple Silicon and Intel Macs, with no Rosetta.

Usage: python3 tools/check_mac_app.py <path/to/App.app> [--min-macos 26.0] [--arm64-only]

Reads Mach-O headers directly, so it runs on Linux too. Exit status 1 if any check fails.
"""
import argparse
import plistlib
import shutil
import struct
import subprocess
import sys
from pathlib import Path

CPU = {0x01000007: "x86_64", 0x0100000C: "arm64", 7: "i386", 12: "arm"}
LC_CODE_SIGNATURE = 0x1D
LC_VERSION_MIN_MACOSX = 0x24
LC_BUILD_VERSION = 0x32
PLATFORM_MACOS = 1


def version(v):
    return (v >> 16, (v >> 8) & 0xFF, v & 0xFF)


def vtuple(s):
    return tuple(int(x) for x in (s.split(".") + ["0", "0"])[:3])


def vstr(t):
    return ".".join(map(str, t[:2] if t[2] == 0 else t))


def thin(data, off=0):
    """One Mach-O slice: (arch, signed, minos or None)."""
    magic = struct.unpack_from("<I", data, off)[0]
    if magic == 0xFEEDFACF:
        hdr = 32
    elif magic == 0xFEEDFACE:
        hdr = 28
    else:
        return None
    cputype, _, _, ncmds = struct.unpack_from("<iIII", data, off + 4)
    signed, minos, p = False, None, off + hdr
    for _ in range(ncmds):
        cmd, size = struct.unpack_from("<II", data, p)
        if cmd == LC_CODE_SIGNATURE:
            signed = True
        elif cmd == LC_BUILD_VERSION and struct.unpack_from("<I", data, p + 8)[0] == PLATFORM_MACOS:
            minos = version(struct.unpack_from("<I", data, p + 12)[0])
        elif cmd == LC_VERSION_MIN_MACOSX:
            minos = version(struct.unpack_from("<I", data, p + 8)[0])
        p += size
    return CPU.get(cputype & 0xFFFFFFFF, hex(cputype)), signed, minos


def slices(data):
    """All slices of a Mach-O file, or None if it is not one."""
    if len(data) < 32:
        return None
    magic = struct.unpack_from(">I", data, 0)[0]
    if magic in (0xCAFEBABE, 0xCAFEBABF):
        n = struct.unpack_from(">I", data, 4)[0]
        if n == 0 or n > 16:  # 0xCAFEBABE is also a Java class file
            return None
        size, out = (32 if magic == 0xCAFEBABF else 20), []
        for i in range(n):
            fields = struct.unpack_from(">iiQQ" if size == 32 else ">iiII", data, 8 + i * size)
            s = thin(data, fields[2])
            if s:
                out.append(s)
        return out or None
    s = thin(data)
    return [s] if s else None


def check(app, min_macos, need):
    problems, notes = [], []
    info = plistlib.loads((app / "Contents" / "Info.plist").read_bytes())
    exe = app / "Contents" / "MacOS" / info.get("CFBundleExecutable", "")
    declared = info.get("LSMinimumSystemVersion")
    if not declared:
        problems.append("Info.plist has no LSMinimumSystemVersion")
    elif vtuple(declared) > vtuple(min_macos):
        problems.append(f"LSMinimumSystemVersion {declared} is newer than the {min_macos} we support")
    prio = info.get("LSArchitecturePriority")
    if prio and prio[0] != "arm64":
        problems.append(f"LSArchitecturePriority {prio} puts arm64 second: Apple Silicon would use Rosetta")
    if info.get("LSRequiresNativeExecution") is False:
        problems.append("LSRequiresNativeExecution is false")

    found = 0
    for f in sorted(p for p in app.rglob("*") if p.is_file() and not p.is_symlink()):
        with open(f, "rb") as fh:
            head = fh.read(8)
            if head[:4] not in (b"\xcf\xfa\xed\xfe", b"\xce\xfa\xed\xfe", b"\xca\xfe\xba\xbe", b"\xca\xfe\xba\xbf"):
                continue
            ss = slices(head + fh.read())
        if not ss:
            continue
        found += 1
        rel = f.relative_to(app)
        archs = {a for a, _, _ in ss}
        missing = need - archs
        if missing:
            problems.append(f"{rel}: has {', '.join(sorted(archs))}, missing {', '.join(sorted(missing))}"
                            + (" (needs Rosetta on Apple Silicon)" if "arm64" in missing else ""))
        for arch, signed, minos in ss:
            if arch == "arm64" and not signed:
                problems.append(f"{rel}: arm64 slice is not signed; Apple Silicon refuses to run it (ad-hoc signing is enough)")
            if minos and declared and minos > vtuple(declared):
                problems.append(f"{rel} ({arch}): built for macOS {vstr(minos)}+, but Info.plist claims {declared}")
            if minos and minos > vtuple(min_macos):
                problems.append(f"{rel} ({arch}): needs macOS {vstr(minos)}, newer than the {min_macos} we support")
    if not exe.is_file():
        problems.append(f"main executable {exe.relative_to(app)} not found")
    notes.append(f"{found} Mach-O files checked; declared minimum macOS {declared}")

    if shutil.which("codesign"):
        r = subprocess.run(["codesign", "--verify", "--deep", "--strict", str(app)], capture_output=True, text=True)
        if r.returncode:
            problems.append("codesign --verify --deep --strict failed: " + r.stderr.strip())
        else:
            notes.append("codesign --verify --deep --strict: OK")
    else:
        notes.append("codesign not available here: run this on the Mac for the signature check")
    return problems, notes


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("app", type=Path)
    ap.add_argument("--min-macos", default="26.0", help="oldest macOS we promise to run on")
    ap.add_argument("--arm64-only", action="store_true", help="do not require an Intel slice")
    a = ap.parse_args()
    need = {"arm64"} if a.arm64_only else {"arm64", "x86_64"}
    problems, notes = check(a.app, a.min_macos, need)
    for n in notes:
        print("note:", n)
    for p in problems:
        print("FAIL:", p)
    print("OK: native on Apple Silicon" + ("" if a.arm64_only else " and Intel") if not problems
          else f"{len(problems)} problem(s)")
    sys.exit(1 if problems else 0)


if __name__ == "__main__":
    main()
