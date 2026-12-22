# Polish pass (2026-12-22)

Goal: fix what the rendered app shows to be wrong, without changing the look, the layout or the wording. Branch
`polish` from `local`. Found by capturing every screen, dialog and setup step in both looks at 1280, 1440 and 1920,
and by `ui/checks/layout-walkthrough.js` (new).

## Tasks

- [x] Bills: "Edit Series…" is cut off at 1280 and 1440 (the table is 80px wider than the sheet)
- [x] Reconcile form: the note under Statement Ending Balance is hidden behind its field
- [x] Register edit row: the date field cuts off the year's last digit
- [x] Focus rings: none on the search box; cut off on the Look switch
- [x] Setup: focus starts on the Quicken file, the first choice, not the bank downloads
- [x] Empty cleared ticks sit 2px above filled ones
- [x] Checkbook: "Check #" loses its "#"
- [x] Column-head rule disappears once the list is scrolled
- [x] Reconcile sums: the statement balance drops to a second line at 1280
- [x] Category Summary: subcategories are not indented
- [x] Text under the size floors in DESIGN.md (Closed tag, chart labels, memos); placeholders too pale
- [x] Two `font` declarations the browser rejects; duplicate and dead rules
- [x] Small alignment: toolbar's right edge, link buttons, matched ring, report back arrow, empty Preferences toolbar

## Verify

- `tools/walkthroughs.sh layout`: nothing reported
- `cargo test --workspace`, clippy, `cargo fmt --all --check`, `tools/walkthroughs.sh` (with `CHROME` set for the reports PDFs)
- Release e2e (`node src-tauri/e2e/app-e2e.js`)
- Captures before and after, both looks
