# 05: Credit card reconcile

**What to build:** Statement dialog (ending date, ending balance, interest/fees), the tick-off view with running difference, Finish / Finish Later / Add Adjustment.

**Blocked by:** 03

**Status:** done

- [x] User stories 16–18 walkable, with a worked sample statement that balances (`ui/checks/reconcile-walkthrough.js`, 37 checks)
- [x] Difference is the most prominent number on the screen (46px; the walkthrough checks nothing else on the sheet is as large)
- [x] Statement step: date (date keys work), new balance, interest, fees; shows last statement's balance to compare with "previous balance"
- [x] Tick-off list grouped Payments and credits / Charges / After the statement date, each with "n of m ticked"; whole row toggles; arrows and Space
- [x] The arithmetic is shown as a line: last statement + charges − payments = ticked balance, next to the statement balance
- [x] Hint names an unticked (or wrongly ticked) transaction that equals the difference exactly
- [x] Finish while off: "Keep looking" is the default; Finish later or add an adjustment ("Reconcile adjustment")
- [x] Finish later keeps ticks; Reconcile… resumes; register header says "reconcile in progress" or "last reconciled"
- [x] Add missing transaction / Edit from the reconcile list; Undo throughout
- [x] Both looks at 1280x800 and 1920x1080 (`.impeccable/review/05/`); detector clean on a static snapshot of the view

## Worked sample (Acme Visa, sample data)

Statement of 12/8/2026: previous balance 1,996.46; payment 1,102.65; charges 64.20, 82.15, 23.48, 58.40, 15.49; interest 14.32; new balance 1,151.85. Netflix (15.49) starts unticked, so the difference starts at 15.49 and the hint points at it. Home Depot (Dec 9) is after the statement date.

## Follow-ups

- No reconcile history screen. Unmarking an R one by one was added in ticket 08 (click the R, with Undo).
- "Use online balance" (Quicken's first option) is left out: no online connection in this app.
- Also changed app-wide: number column headings right-aligned; the toolbar message wraps in place instead of pushing buttons to a second row.
