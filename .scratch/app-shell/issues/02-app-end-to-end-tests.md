# 02: End-to-end tests on the built app

**Status:** in progress (suite green; print still a hand check)

**What to build:** Tests that drive the built app, not a browser page, so behaviour that differs
inside the app window (printing, saving files, the content-security policy, saved settings) is
caught. Linux only: macOS has no WebDriver for app windows, so the Mac side stays the CI launch
test plus hand checks.

`src-tauri/e2e/app-e2e.js`: tauri-driver + WebKitWebDriver, plain W3C WebDriver over `fetch`
(no npm packages), throwaway HOME per run, starts Xvfb itself when there is no display.
Run: `(cd src-tauri && cargo build --release --features e2e) && node src-tauri/e2e/app-e2e.js`

## Tasks

- [x] `tauri-driver` 2.2.0 (`cargo install tauri-driver --locked`)
- [x] `webkit2gtk-driver` (developer, sudo), 2026-12-13
- [x] Suite written: opens, every screen, 5 reports, Reconcile, new transaction, no CSP
      refusals, look survives a restart, recovery key file reaches the disk
- [x] First run; fix what it finds (2026-12-13): the suite's W3C element key had a typo (`…cecc`
      for `…cecf`), so no click worked; the All Transactions placeholder has an `h2`, not an `h1`.
      Then 23/23, twice in a row.
- [x] "Save as a file…" for the recovery key: confirmed broken in the app (blob download wrote
      nothing, yet it said "Done"). Now the Rust command `save_key_file` writes it to the Desktop
      under a free name and the screen says where; a failure says so and keeps Continue off.
      Simpler for the user than a save dialog, and no new dependency.
- [x] Print (Reports, recovery key): `window.print()` does nothing in the macOS app window, so the
      `print_page` command asks the web view to print (ticket 04). Still a hand check on the Mac.
