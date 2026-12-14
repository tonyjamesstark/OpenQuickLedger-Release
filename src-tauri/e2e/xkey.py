"""Press keys on the X display through the XTEST extension, for native windows WebDriver can't reach (a menu, a Save
dialog). Each argument is a key name (Escape, Return), ctrl+<key>, or text:<characters> to type.
Run: python3 xkey.py ctrl+a "text:/tmp/key.txt" Return"""
import ctypes
import sys
import time

x11, xtst = ctypes.CDLL("libX11.so.6"), ctypes.CDLL("libXtst.so.6")
x11.XOpenDisplay.restype = ctypes.c_void_p
x11.XKeysymToKeycode.argtypes = [ctypes.c_void_p, ctypes.c_ulong]
x11.XStringToKeysym.restype = ctypes.c_ulong
xtst.XTestFakeKeyEvent.argtypes = [ctypes.c_void_p, ctypes.c_uint, ctypes.c_int, ctypes.c_ulong]
x11.XFlush.argtypes = x11.XCloseDisplay.argtypes = [ctypes.c_void_p]
NAMES = {"/": "slash", ".": "period", " ": "space", "-": "minus", "_": "underscore"}
SHIFTED = set("_") | set(map(chr, range(65, 91)))

d = x11.XOpenDisplay(None)
if not d:
    sys.exit("no X display")
code = lambda name: x11.XKeysymToKeycode(d, x11.XStringToKeysym(name.encode()))


def press(name, mods=()):
    for m in mods:
        xtst.XTestFakeKeyEvent(d, code(m), 1, 0)
    xtst.XTestFakeKeyEvent(d, code(name), 1, 0)
    xtst.XTestFakeKeyEvent(d, code(name), 0, 0)
    for m in reversed(mods):
        xtst.XTestFakeKeyEvent(d, code(m), 0, 0)
    x11.XFlush(d)
    time.sleep(0.02)


for arg in sys.argv[1:]:
    if arg.startswith("text:"):
        for ch in arg[5:]:
            press(NAMES.get(ch, ch), ("Shift_L",) if ch in SHIFTED else ())
    elif arg.startswith("ctrl+"):
        press(arg[5:], ("Control_L",))
    else:
        press(arg)
x11.XCloseDisplay(d)
