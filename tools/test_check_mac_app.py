"""Tests for check_mac_app.py with synthetic Mach-O files. Run: python3 -m unittest discover tools"""
import plistlib
import struct
import sys
import tempfile
import unittest
from unittest import mock
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import check_mac_app as c  # noqa: E402

ARM64, X86_64 = 0x0100000C, 0x01000007


def macho(cpu, signed=True, minos=(26, 0, 0)):
    cmds = struct.pack("<IIIIII", c.LC_BUILD_VERSION, 24, c.PLATFORM_MACOS,
                       minos[0] << 16 | minos[1] << 8 | minos[2], 15 << 16, 0)
    if signed:
        cmds += struct.pack("<IIII", c.LC_CODE_SIGNATURE, 16, 0, 0)
    ncmds = 2 if signed else 1
    return struct.pack("<IiIIIIII", 0xFEEDFACF, cpu, 0, 2, ncmds, len(cmds), 0, 0) + cmds


def fat(*parts):
    hdr = struct.pack(">II", 0xCAFEBABE, len(parts))
    off, body, table = 4096, b"", b""
    for cpu, data in parts:
        table += struct.pack(">iiIII", cpu, 0, off + len(body), len(data), 12)
        body += data + b"\0" * (-len(data) % 4096)
    return (hdr + table).ljust(off, b"\0") + body


def make_app(root, exe_bytes, extra=None, minimum="26.0"):
    app = root / "Test.app"
    (app / "Contents" / "MacOS").mkdir(parents=True)
    info = {"CFBundleExecutable": "Test"}
    if minimum:
        info["LSMinimumSystemVersion"] = minimum
    (app / "Contents" / "Info.plist").write_bytes(plistlib.dumps(info))
    (app / "Contents" / "MacOS" / "Test").write_bytes(exe_bytes)
    for rel, data in (extra or {}).items():
        (app / rel).parent.mkdir(parents=True, exist_ok=True)
        (app / rel).write_bytes(data)
    return app


BOTH = {"arm64", "x86_64"}


class CheckMacApp(unittest.TestCase):
    def run_check(self, exe, need=BOTH, **kw):
        # The synthetic Mach-Os carry a placeholder signature that real codesign (on a Mac) rejects.
        with tempfile.TemporaryDirectory() as d, mock.patch.object(c.shutil, "which", return_value=None):
            return c.check(make_app(Path(d), exe, **kw), "26.0", need)[0]

    def test_universal_signed_passes(self):
        self.assertEqual(self.run_check(fat((X86_64, macho(X86_64)), (ARM64, macho(ARM64)))), [])

    def test_intel_only_needs_rosetta(self):
        p = self.run_check(macho(X86_64))
        self.assertTrue(any("missing arm64" in x and "Rosetta" in x for x in p), p)

    def test_arm64_only_is_fine_when_asked(self):
        self.assertEqual(self.run_check(macho(ARM64), need={"arm64"}), [])
        self.assertTrue(any("missing x86_64" in x for x in self.run_check(macho(ARM64))))

    def test_unsigned_arm64_slice_fails(self):
        p = self.run_check(fat((X86_64, macho(X86_64)), (ARM64, macho(ARM64, signed=False))))
        self.assertTrue(any("not signed" in x for x in p), p)

    def test_intel_helper_inside_bundle_fails(self):
        good = fat((X86_64, macho(X86_64)), (ARM64, macho(ARM64)))
        p = self.run_check(good, extra={"Contents/Resources/helper": macho(X86_64)})
        self.assertTrue(any(x.startswith("Contents/Resources/helper") for x in p), p)

    def test_slice_newer_than_promised_macos_fails(self):
        p = self.run_check(fat((X86_64, macho(X86_64)), (ARM64, macho(ARM64, minos=(27, 0, 0)))))
        self.assertTrue(any("needs macOS 27" in x for x in p), p)

    def test_missing_minimum_version_fails(self):
        p = self.run_check(fat((X86_64, macho(X86_64)), (ARM64, macho(ARM64))), minimum=None)
        self.assertIn("Info.plist has no LSMinimumSystemVersion", p)

    def test_java_class_file_is_not_macho(self):
        self.assertIsNone(c.slices(b"\xca\xfe\xba\xbe\x00\x00\x00\x34" + b"\0" * 40))


if __name__ == "__main__":
    unittest.main()
