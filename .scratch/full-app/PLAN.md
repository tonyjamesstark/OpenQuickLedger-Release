# Full application: build order (2026-12-13)

The user asked to go on to the whole application after the first Mac build (PR #2). This is the order of work
and its checklist; each item points at its ticket, which holds the detail. PLAN.md stays the master plan.

## Decisions

- 2026-12-13: stay on Tauri; formal MVC with as much as possible in Rust. `docs/adr/0002-mvc-in-rust.md`.
  Branch `mvc`, from `first-run`.

## Order

1. Mac feedback from PR #2: `.scratch/app-shell/issues/04-mac-feedback.md`
   - [x] Icons (title bar, grey frame on macOS 26)
   - [x] Save dialog for the recovery key
   - [x] Print through the native web view
   - [x] Redo in the register
   - [x] Right-click menus
   - [x] All Transactions register: moved into step 2, done there
2. MVC in Rust (ADR 0002). Each step ends with its walkthroughs passing against the dev server.
   - [x] Workspace, `crates/core` with the book model and file format, sample book as a JSON fixture,
         `Session`/`Intent`/`Reply`, region cache, `crates/devserver`, `ui/driver.js`, Tauri `dispatch`
   - [x] Sidebar, register, editing, splits, transfers, filters, date keys, undo/redo (register walkthrough
         28/28 on the dev server; e2e register, save and reopen, right-click pass in the Tauri app)
   - [x] quicken-keys (33/33) and messages (27/27) walkthroughs on the dev server; the messages audit reads
     the Rust sources now
   - [x] Menus and right-click menus routed in Rust (`menu.rs`; context walkthrough 17/17 on the dev server)
   - [x] Accounts and first-run setup (setup walkthrough 64/64; the dev server's /store lets it damage the saved file)
   - [x] Import: QFX/CSV parsing, matching, merging, import forms and summary (import walkthrough 46/46;
     the dev server takes POST /book so a walkthrough can set up a case)
   - [x] Reconcile: statement step, Clr list and difference, finish, adjustment, stamp (reconcile walkthrough 40/40)
   - [x] Bills and reminders: Mark as Paid, Skip, reminder form, PAID stamp, Schedule… (bills walkthrough 25/25)
   - [x] Reports: list, five reports, dates and accounts, drill-down, print, rep-* menu items (reports
     walkthrough 34/34 including the one-page PDFs; setup walkthrough 64/64, its Reports check restored)
   - [x] Password and recovery key, hashing with `sha2` (password walkthrough 48/48); Preferences; the gate and
         dialog-form infrastructure that setup, import, bills and reconcile reuse
   - [x] Remove the old JS (driver.js is the page's only script); e2e on the built app 24/24, setup, every
     screen and the Save dialog checks restored
   - [ ] PR build and Mac hand checks
   - [x] All Transactions, built on the new core (all walkthrough 22/22): every account with an Account column,
     its own filters and search; Return, double-click or the account name opens the transaction in its register.
     Editing in place, cleared ticks and the right-click menu came in step 6.
   - [x] Triple code review fixes: register keys with nothing focused (`data-idle-keys`), QFX dates that aren't
     ASCII, sums that can't overflow (`format::total`; typed amounts capped at $99,999,999,999.99), unknown fields
     kept on every type, saved dates checked on load, the dev server survives a panic in one client
   - [x] Wider tests: `monkey.rs` random walks over the controls each page shows, with awkward values, checking
     no panic, the book loads back and nothing typed reaches the page unescaped (`MONKEY_SCALE=40 cargo test
     --release -p oql_core monkey` for a long run); `tools/walkthroughs.sh` runs every walkthrough against a
     fresh dev server (392/392); e2e 25/25 with a key check in the built app
   - [x] Coverage (2026-12-14): `tools/coverage.sh [--missing]` measures lines run by `cargo test`, every
     walkthrough (through an instrumented dev server) and the app e2e (an instrumented debug build). Before: 86.2%
     from `cargo test` alone; 94.8% counting walkthroughs and e2e. After: 98.1% (7,528 lines, 161 not fully run),
     tests: core 129, reader 34, store 21, dev server 2; walkthroughs and e2e 457/457. Lines never run, and why:
     the Mac-only and native-dialog paths in `src-tauri/src/main.rs` (Save and Open dialogs, menu-bar clicks:
     WebDriver can't reach them; Mac print and the Keychain don't build on Linux); `Store`'s default methods for
     stores that never lock; the dev server's 500 for a controller panic; `monkey.rs` failure messages; an
     `unreachable!` and a few no-op match arms and braces. Removed as dead: `open_in_register`'s `edit` flag and a
     `parse_amount` branch no input reaches. A Quicken amount stored as unreadable text or binary
     still reads as 0, but the reader's report now fails "Every amount is a number" and setup and import list
     where (up to five places), so the user can type it (decided 2026-12-16).
3. Quicken 2017 reader, PLAN.md §5 (front-end independent). Built against synthetic fixtures made from the
   model in `docs/research/quicken-2017-model.md`; proved on the user's file when the developer has a copy.
   - [x] `qmac-reader` crate: reads a private copy (`data` or `catalog`, plus `data-wal`), staging layer (every
     table, entity names from `Z_PRIMARYKEY`), synthetic fixture (`qmac-fixture`), `qmac-read` report
   - [x] Mapping to accounts, transactions, splits, transfers, categories, payees, reminders; decimal amounts
   - [x] Validation report (splits sum, transfer legs pair, sub-cent amounts, repeat rules, balances to compare)
   - [x] Into the app: setup's "Bring in my Quicken 2017 file" (system Open dialog) reads it, shows what came in
     and starts the book (`crates/core/src/quicken.rs`; quicken walkthrough 24/24; e2e in the built app).
     After setup, File > Import Quicken 2017 File… adds to the book (step 6).
   - [ ] Prove on the user's real file: run `qmac-read` on a copy, compare balances, settle the status codes
     2026-12-14, a small file made in Quicken 2017 on the Mac (3 accounts, 4 transactions) against its QMTF export:
     every account, balance, transaction and category matches. Found and fixed: Quicken stores a date at 12:00 UTC
     (it read as the next day, so reports to today left it out); category type ZTAG.ZTYPE (2 income, 1 expense,
     0 transfer) now marks income for reports. Still open: the status codes (all four were 0/80, uncleared).
4. Store: `.scratch/data-store/issues/01-encrypt-local-db.md` (SQLCipher, Keychain key, recovery key, backups)
   - [x] Replace book.json with the SQLCipher store (`crates/store`), behind the core `Store` trait
   - [x] Encryption checklist in the ticket (e2e on the built app; overhead in `store-plan.md`)
   - [x] Setup asks for the recovery key before it finishes (setup and quicken walkthroughs, e2e: book.keys holds it)
5. Register follow-ups (interface-design 03): transfer inside a split line, Memo/Notes and details inspector,
   sort by column header.
   - [x] Transfer inside a split line: each transfer line keeps its own leg in the other account (made, updated,
         moved, removed with the line); the leg opens only in its split; Quicken split transfers come in paired
   - [x] Memo/Notes and the details inspector: Memo in the edit bar and under the payee; Details (toolbar, View menu,
     Shift-Cmd-I) shows the selected transaction, its split lines, where a transfer goes, with links to the other side.
     A strip under the register, beside it from 1600 px wide.
   - [x] Sort by column header: click to sort, again to reverse; blanks stay last, ties keep date order, Balance is
     blank off date order. Per session, not saved.
6. Shortcuts left from earlier steps (`ponytail:` in the code), most useful first.
   - [x] Menu bar greys out what can't apply (`menu::off`): no selection, wrong screen, nothing to undo, no report
     open, a dialog up. While a transaction is edited items stay on and say why; Import Quicken 2017 File stays
     on. View > All Transactions added. e2e reads the native menu's states (`menu_states`).
     Mac hand check: with Undo greyed, Cmd-Z in a text field undoes typing there.
   - [x] All Transactions: editing in place (Check # moves into the edit bar), cleared ticks, Delete with the next row
     picked, right-click menu with Go to Register, menu-bar items, its own sort (Account column too). The picked row is
     the register's too (`ui.id`/`ui.reg.sel`), so the register's code does the work.
   - [x] Import a Quicken 2017 file into a book already in use: File > Import Quicken 2017 File… adds to the book, one
     Undo. Accounts, transactions and bills are known by Quicken's ID (a book from before IDs: same name and kind,
     then same date and amount, payee breaking ties); what was deleted here comes back (step 7). Takes
     Quicken's opening balance only when older history came in; other names come in new ("(Quicken)" on a clash).
     Transfers whose other side was already there join it. Says what came in and each merged balance.
7. Review fixes (2026-12-17): the third review (mattpocock standards and spec, pstack interrogate and
   thermo-nuclear, ponytail-review) and a test audit (67 mutations, 47 survived). Repros kept with each fix.
   Decided by the developer: bringing the Quicken file in again restores what was deleted in the app (a
   transaction, and so also an account or a bill); nothing already there is doubled or changed.
   - [x] Store: a damaged book is never backed up over good backups; migrating book.json checks the book reads
     and keeps book.json.bak; an empty book.db (or one with no book) is damage, not a first run, and reads a
     book.json beside it; a Keychain error falls through to the password or recovery key
   - [x] Quicken reader: transfers pair one to one, nearest date; a transfer whose other side was deleted is
     unpaired and reported; a missing date is reported, not 2001-01-01; repeat rules it can't follow exactly
     (nth weekday, last day, twice a month, an end date or count) are reported, and ended bills skipped;
     account and bill IDs (ZGUID) read
   - [x] Quicken import, a file with nothing new changes nothing: accounts and bills known by Quicken's ID (renames and
     name clashes don't double them); names differing only in case stay apart; deleted transactions, accounts
     and bills come back; moved transactions found in any account; Quicken's opening balance taken only when
     older history came in; a lone transfer links to the side already there; transfers to accounts that didn't
     come in say so; Quicken's built-in Transfer categories aren't kept; nothing new means no Undo step and no
     save; notes say each thing once, in the right number
   - [x] App: Delete from a menu or key never removes a hidden row; monthly and yearly bills keep their day
     (31st, Feb 29); a bill whose payee has no letters claims no download; reconciling a loan takes the amount
     owed; a bill can't be paid from a closed account; "12,50" refused, QFX "+12.00" and "-12.000" read,
     two-digit years read as the nearest; a bank file downloaded again with new IDs isn't doubled; cancelling
     the print sheet doesn't count the recovery key as printed
   - [x] Tests: one for each surviving mutation; stress tests shorter by default; the Quicken fixture built
     once; no test depends on the clock, the time zone, a fixed port or a shared temp folder
   - [x] Structure: one list state for the register and All Transactions; one "does this menu item apply"
     rule; `add_to_book` split by job; Quicken's ID a typed field; sort column and cleared mark as types;
     lines within 120; the e2e hook behind a feature; the `Store` trait without pretend defaults; test
     support out of `controller.rs`; stale docs (step 6 above, qmac-reader.md, app-shell 04)

## Verify

- `ui/checks/*-walkthrough.js` (setup without `?sample`), `cargo test`, `cargo clippy`, `cargo fmt --check`,
  `cargo build --release --features e2e` then `node src-tauri/e2e/app-e2e.js`, then a PR build and the Mac hand checks listed in each ticket.
- `tools/coverage.sh --missing` (cargo-llvm-cov) for the lines no test runs.
