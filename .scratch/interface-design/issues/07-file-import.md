# 07: File import

**What to build:** Drag a BofA QFX or CSV onto the window (or File > Import), a short summary of what came in, new and matched marks in the register, and the Last Downloaded / Not Reviewed filters.

**Blocked by:** 03

**Status:** done

- [x] User stories 22–24 walkable (`ui/checks/import-walkthrough.js`, 46 checks, with invented BofA-format files in `ui/checks/fixtures/`)
- [x] Wording reviewed for plain language: every error says what went wrong and what to do next, in the user's words (download "as a Quicken file (.qfx) or a spreadsheet (.csv)", "Check the dates you picked", "choose Reopen account")
- [x] Two ways in: drop a file anywhere on the window (a full-window "Drop the file to import it" target appears while dragging), or Import file…, which opens a short how-to for the BofA website with its own drop area and Choose file…
- [x] No accept step, as in Quicken for Mac: downloads go straight into the register, cleared. The summary dialog that follows offers Undo import
- [x] Matching: same amount within 3 days before to 7 days after the typed date, or the same check number; a match keeps the typed payee, category and split and records the bank's wording (shown on hover). Already-imported transactions (same bank ID) are left out; a file with nothing new says so
- [x] New downloads: bank names cleaned to a payee already in use ("KROGER #0417 CINCINNATI OH" → Kroger), else store numbers and town trimmed ("Walgreens"); category from the last time that payee was paid, else left blank and the summary says how many have none
- [x] A download that matches a scheduled bill (same account, amount and payee, within 10 days) marks the bill paid and moves it to its next date
- [x] Account: QFX account number (last 4) picks the account; an unknown number is asked once and remembered; CSV has no number, so it asks, with the open account chosen. Closed and hidden accounts are not offered
- [x] Marks: New is a labelled blue tag (needs a look); Matched is a small blue ring (nothing to do). Clicking a mark, or editing the transaction, marks it reviewed; the register notice offers Show them / Mark all reviewed; the sidebar shows a blue dot on accounts with unreviewed downloads
- [x] Status filter gains a Downloads group: Not reviewed, From the last import
- [x] Both looks at 1280x800 and 1920x1080 (`.impeccable/review/07/`); detector clean on the register snapshot (dialog snapshots flag only the page beneath the dialog, which a static snapshot can't show as modal)

## Also changed app-wide

- Register search box shrinks instead of wrapping to a second line when filters are wide.
- Account notes now say "account ending 4821"; "last import" in the header comes from real imports.

## Follow-ups

- The parsing here is prototype JavaScript for the screens. The real importers (QFX/OFX via an SGML pre-pass, CSV) live in the Rust core (`import/`, PLAN.md §5) and must pass the same fixture cases.
- Check the BofA website wording ("Download", file type names) and real file layouts against the user's own downloads in ticket 10.
- No way yet to undo a single wrong match or to match a pair by hand (Quicken lets you drag one onto the other).
- The bank's own balance (LEDGERBAL in QFX) is read but not shown; could back "Use online balance" in reconcile later.
- QIF is not offered here: it belongs to bringing over the old Quicken data, not to bank downloads.
- In the Tauri app, File > Import… and drop come from the native menu and window; the prototype uses the toolbar button.
