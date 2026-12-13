# 03: Menu-bar menus, no sample data, first-run setup

**Status:** in progress

**What to build:** The app starts empty instead of with invented sample data, keeps what the user
enters between launches, walks him through a short setup on first open (bring data in, choose
the look), and has real Mac menu-bar menus that drive the same actions as the buttons and keys.

## Decisions

- **Sample data moves to `ui/checks/fixtures/`** (`sample-data.js`, `sample-history.js`). The
  app loads it only when the page URL carries `?sample`; the walkthroughs run with
  `index.html?sample`. Sample mode never saves.
- **Saving:** the whole book is one JSON document. In the app it is `book.json` in the app data
  folder (macOS: `~/Library/Application Support/org.openquickledger.app/`), written atomically
  (temp file, then rename; the previous one kept as `book.json.bak`) by the Rust commands `load_book` / `save_book`; in a plain browser
  page it goes to `localStorage`. Saved right after every change (nothing waits for quit). A stopgap until
  the SQLite store and encryption (`data-store/01`): marked `ponytail:`.
- **Today** is the Mac's local date (sample mode keeps 2026-12-10, which the checks rely on).
- **First run** (no accounts yet): Welcome, then "How do you want to start?":
  - *Quicken 2017 file*: shown, but says it is not ready yet (the reader is Phase 1).
  - *Bank downloads*: import QFX/OFX/CSV; a file for an account we do not have yet creates it
    (name and type from the file, balance from the file's ledger balance when it has one).
  - *Type in accounts*: name, type, balance today.
  Then the look (File Drawer or Checkbook), then Done. Back works on every step. The book keeps
  the step (`setup`), so quitting part-way reopens setup there; finishing clears it.
- **A typed balance is the balance today.** The account remembers that day (`balDate`); imported
  transactions dated on or before it are already in that balance, so the opening absorbs them.
- **New account** is also available any time: File > New Account… and "Add account" under the
  sidebar's accounts.
- **Password and recovery key** stay in Settings, not in setup: they protect nothing until the
  database is encrypted. Settings is truthful about it (no invented "saved on" date). The
  password is kept as a SHA-256 hash in the book, never as text.
- **Menus** are native (Tauri menu API), built in `src-tauri/src/menu.rs`. Each custom item sends
  its id to the page, where `menuCommand(id)` runs the same function as the matching button or
  key. Cut, Copy, Paste and Select All are the system's own items, so text fields keep working.
  Menus follow Quicken 2017's names (Preferences…, Reconcile Account…): OpenQuickLedger, File, Edit, View, Transactions, Accounts,
  Bills, Reports, Window (no Help menu yet: there is no help book). Items that do not apply say so in the message line instead of
  being greyed out (ponytail: live enabling needs a state sync with Rust).

## Tasks

- [x] Move sample data to fixtures; `?sample` loads it; band label only in sample mode
- [x] Book load/save: Rust commands, atomic write; localStorage fallback; save after changes
- [x] Empty book renders: sidebar, register, Bills, Reports, Settings with no accounts
- [x] New Account form (sidebar button, File menu)
- [x] Import creates an account from a file when none fits
- [x] First-run setup screens
- [x] Password/recovery key persisted, no invented values
- [x] Native menus and `menuCommand`
- [x] Walkthroughs pass with `?sample`; new `setup-walkthrough.js`
- [x] `cargo build --release` on Linux; app opens to setup, survives a restart with data
- [x] e2e suite updated for the empty first launch: 23/23 on the built app (2026-12-13)

## Verification (2026-12-12)

- Walkthroughs, all green: bills 25, import 46, messages 27, password 48, keys 33, reconcile 40,
  register 26, reports 34 (Chromium: `CHROME=~/.cache/ms-playwright/chromium_headless_shell-1255/*/chrome-headless-shell`),
  setup 36 (new). Run with `index.html?sample`, except setup (plain `index.html`).
- Built app (`cargo build --release`) under Xvfb with a throwaway HOME, driven by XTEST keys: opens
  on Welcome with the menu bar; setup by keyboard; Ctrl+, opens Settings through the menu;
  Ctrl+N outside a register says where to go; `book.json` and `book.json.bak` written to
  `~/.local/share/org.openquickledger.app/`; reopened straight to the account's register.


## Review fixes (2026-12-12)

From the interrogate review (I) and the thermo-nuclear (T), code-review standards/spec (S) and
ponytail (P) reviews.

- [x] I1 Damaged or wrong-shape `book.json`: warning in the band on every screen, no setup, no crash
- [x] I2/I4 Typed balance is today's balance: imported rows dated on or before it adjust the opening
- [x] I3 Card or loan with a credit balance (minus sign) keeps its sign
- [x] I5 During setup a file defaults to "A new account…"; so does a file naming another account
      number, even from a register (found while testing)
- [x] I6 Setup resumes where it stopped; a file brought in on any setup step goes to the bank step
- [x] I7/T1 One shortcut table (`KEYS`, ui/menu.js): keys and menu run `menuCommand`; one edit guard
- [x] I8 A refused report menu item leaves the report as it was
- [x] T2 Gate screens register in `GATE_SCREENS`; import asks the gate screen, not `gate.screen`
- [x] T3 One account form and reader (`accountFields`, `readAccount`); no `{ create }` target
- [x] T4 "No accounts" is its own view (`empty`), chosen once by `pickView`
- [x] T5 Save-on-render marked `ponytail:`
- [x] T6/T7 Account types as objects; sample security seeded in `sampleGates`; `D.security`
      direct; `EDITING`/`blockedByEdit`, `signedMoney`; `menu::forward` inlined; menu code in ui/menu.js
- [x] S Wrong `nameError` comment; long lines in new code wrapped; one form `change` listener; swatch note
- [x] S Spec: Preferences… / Reconcile Account…; Redo; Shift-Cmd-N Add Split Line; .ofx in setup
      text; CSV balance from the newest row; `today` refreshed each render; .bak recorded above
- [x] P1 Password can be turned on only once a recovery key exists
- [x] P3 Drops ignored behind the password screen
- [x] P4 Walkthrough: password and recovery key survive a reopen; menu keys checked against `KEYS`
- [x] Preferences no longer claims encryption; Net Worth on an empty book says "Net worth"
- [x] All walkthroughs, `cargo build --release`, real app under Xvfb

Left as is: Cmd-Delete is not on Delete Transaction (it would take Cmd-Delete from text fields);
the extra menu items (Find, looks, review, hidden accounts, named reports) stay as menu forms of
existing buttons. Long message strings stay on one line so the messages audit can read them.

### Verification after the fixes (2026-12-12)

- Walkthroughs: bills 25, import 46, messages 27, password 48, keys 33, reconcile 40, register 26,
  reports 34, setup 67 (31 new checks, one per fix; setup run three times in a row).
- `cargo build --release`: clean.
- Built app under Xvfb (throwaway HOME): quit on "Your accounts" saved `"setup":"hand"` and the
  relaunch reopened that step; Cmd-N then Cmd-D through the menu refused the duplicate with "Save
  or cancel the transaction you are editing first."; Preferences without a recovery key offers no
  password; a `book.json` of `{"seq":1,"accounts":5}` showed the damaged-file warning, ran a
  minute without crashing, and was left byte-for-byte as it was.

## Follow-ups

- Menu items are never greyed out; they explain instead.
- Not checked on a Mac: `crypto.subtle` at the `tauri://` origin (password and key hashes need it),
  `execCommand("undo"/"redo")` in WKWebView, and the menu keys reaching the menu before the page.
