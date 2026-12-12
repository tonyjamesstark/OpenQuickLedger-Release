# 0001: Ship a universal, native Mac build that never needs Rosetta

Date: 2026-12-12. Status: accepted. Amended the same day: minimum set to macOS 26 Tahoe, the last release for Intel Macs.

## Context

The project exists because Quicken 2017 is an Intel-only app (all 28 of its binaries are
x86_64; `tools/check_mac_app.py` on it lists each one), and it runs on Apple Silicon only
through Rosetta, which macOS 28 removes. The replacement must not repeat that.

We do not yet know the user's Mac (Phase 0). It may be Apple Silicon, or an Intel Mac that he
replaces later. macOS 26 is the last release for Intel Macs, so a new Mac will be Apple Silicon.
His data and the app must move with him.

## Decision

- **One universal binary** with arm64 and x86_64 slices:
  - `tauri build --target universal-apple-darwin`
  - needs the Rust targets `aarch64-apple-darwin` and `x86_64-apple-darwin`
  - the same `.app` runs natively on either kind of Mac, with no Rosetta prompt
- **Everything inside the bundle is universal too**: sidecars, helper tools, dylibs and any
  bundled native library (SQLite, SQLCipher). Python stays dev tooling and is never shipped.
- **Ad-hoc signed** (`bundle.macOS.signingIdentity: "-"`):
  - Apple Silicon refuses to run an arm64 binary with no signature at all
  - ad-hoc is enough, and the plan's no-Apple-Developer-ID decision stands
  - he clears Gatekeeper once per install: System Settings > Privacy & Security > Open Anyway
    (macOS 15 and later no longer offer it through Control-click)
- **Minimum macOS 26 Tahoe** (`bundle.macOS.minimumSystemVersion: "26.0"`):
  - Tahoe is the last macOS for Intel Macs and the oldest the developer needs; Golden Gate
    (macOS 27) and later run only on Apple Silicon, so the Intel slice covers Intel Macs on Tahoe
  - Tahoe's WebKit has everything the UI uses (`<dialog>`, `:has()`, `:focus-visible`), so there
    are no old-WebKit fallbacks; macOS refuses to open the app on anything older
- **Files stay portable**: the data file is plain SQLite with decimal amounts as text, the same
  on both architectures. No architecture-specific caches go in the document.
- **Checked on every build**: run `python3 tools/check_mac_app.py <the built .app>` on the
  Mac. It fails if any Mach-O in the bundle lacks an arm64 or x86_64 slice, if an arm64 slice is
  unsigned, or if any slice or `LSMinimumSystemVersion` needs a newer macOS than 26.0. It also
  runs `codesign --verify --deep --strict` when `codesign` exists. Then launch the app on an
  Apple Silicon Mac and confirm Activity Monitor's Kind column says "Apple", not "Intel".
- **Built in CI** (added 2026-12-12): `.github/workflows/mac-build.yml` builds on a `macos-26`
  (Apple Silicon) runner, runs the checker, then launches the app with `arch -arm64` on
  `macos-26` and `arch -x86_64` on `macos-26-intel`. `arch` refuses to start a binary that lacks
  that slice, so a launch that stays up proves each Mac runs it natively. The `.dmg` and zipped
  `.app` are the run's artifact.

## Consequences

- Builds take about twice as long and the app is about twice the size; both are small for this
  app.
- Every native dependency must build for both targets; one that cannot is not used.
- If Phase 0 shows an Apple Silicon Mac and we later want a smaller app, `--arm64-only` in the
  checker and `--target aarch64-apple-darwin` drop Intel. That is the only change needed.
