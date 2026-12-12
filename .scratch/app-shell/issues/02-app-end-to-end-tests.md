# 02: End-to-end tests on the built app

**Status:** in progress (blocked on `webkit2gtk-driver`)

**What to build:** Tests that drive the built app, not a browser page, so behaviour that differs
inside the app window (printing, saving files, the content-security policy, saved settings) is
caught. Linux only: macOS has no WebDriver for app windows, so the Mac side stays the CI launch
test plus hand checks.

`src-tauri/e2e/app-e2e.js`: tauri-driver + WebKitWebDriver, plain W3C WebDriver over `fetch`
(no npm packages), throwaway HOME per run, starts Xvfb itself when there is no display.
Run: `(cd src-tauri && cargo build --release) && node src-tauri/e2e/app-e2e.js`

## Tasks

- [x] `tauri-driver` 2.2.0 (`cargo install tauri-driver --locked`)
- [ ] `webkit2gtk-driver` (developer, sudo): apt was held up by an earlier install
- [x] Suite written: opens, every screen, 5 reports, Reconcile, new transaction, no CSP
      refusals, look survives a restart, recovery key file reaches the disk
- [ ] First run; fix what it finds
- [ ] "Save as a file…" for the recovery key: expected to fail in the app (blob download); the
      app also says "Done" whether or not a file was written. Needs a native save dialog.
- [ ] Print (Reports, recovery key): `window.print()` does nothing in the macOS app window;
      needs a native print command. Hand check on the Mac.
