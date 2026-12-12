# 01: Tauri shell, built on Linux and by GitHub for Mac

**Status:** done, except opening it on his Mac

**What to build:** A Tauri 2 app that opens the `ui/` prototype in a window. Build it here on
Linux, and have GitHub Actions build the universal Mac app, check it with
`tools/check_mac_app.py`, and launch it on Apple Silicon and Intel (ADR 0001).

## Decisions

- `src-tauri/` at the root; `frontendDist` is `../ui`, so the prototype is the app as-is.
  `ui/checks/` ships inside it too; it is small and harmless until the real front end exists.
- Bundle: `minimumSystemVersion` 26.0 (Tahoe), ad-hoc `signingIdentity "-"`, icons from
  `tools/make_icons.py` (no image library needed).
- CSP: own files only; inline `style=` attributes allowed (the prototype uses them), so Tauri's
  style nonce is turned off with `dangerousDisableAssetCspModification: ["style-src"]`.
- CI uses the prebuilt Tauri CLI through `npx @tauri-apps/cli@^2`, and needs no other actions.
- Linux needs system libraries, installed by the developer with `sudo`.

## Tasks

- [x] `src-tauri/` (Cargo.toml, build.rs, main.rs, tauri.conf.json), icons, Cargo.lock
- [x] `.github/workflows/mac-build.yml`: build, check, launch on arm64 and x86_64
- [x] PLAN and ADR 0001: CI builds the Mac app
- [x] Linux system libraries installed (developer, sudo)
- [x] `cargo build --release` on Linux; the app launches and shows the register (under Xvfb;
      about 25 s to first window there, from a D-Bus portal timeout with no desktop session)
- [x] Register toolbar fits one row at 1280 px with the new Edit button; messages take their
      own line instead of squeezing
- [x] First CI run green (run 49031680361, 2026-12-12): universal build, checker, launch on
      macos-26 (arm64) and macos-26-intel (x86_64). The first run failed in the checker tests
      (real codesign on the runner); fixed in the tests.
- [ ] Download the artifact and open it on his Mac (Open Anyway once)

## Follow-ups

- `window.print()` does nothing in Tauri's macOS webview, so Reports' "Print or Save as PDF…"
  needs a native print command before it ships.
- The icon is a placeholder; it gets reworked later (`tools/make_icons.py` writes every size,
  so replace the drawing there or swap in a designed 1024px PNG).
