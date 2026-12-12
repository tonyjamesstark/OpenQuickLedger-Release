# 10: Check against the user's Quicken

**What to build:** Compare the prototypes with the user's own Quicken 2017 screenshots (register, split, reconcile, reports, Bills & Income); list every difference that would trip his habits, and fix or note each.

**Status:** done without screenshots (none are coming). Each difference was settled from the app
itself in ticket 12: Quicken's words, our layout only where it is a clear improvement.

- [x] First pass against the Quicken 2017 app itself (`docs/research/05-quicken-2017-app.md`), 2026-12-12
- [x] ~~Screenshots received~~: none are coming
- [x] Differences listed and resolved (ticket 12)

## Differences found from the app (before screenshots)

Fixed in the prototype:

- [x] Date keys: added `.` `>` `,` `<` (a week), `w` `k`, `m` `h`, `y` `r` (period start and end,
      repeating). Previously only `t` `+` `-`. (`ui/checks/quicken-keys-walkthrough.js`)
- [x] Cmd-E edits the selected transaction; Opt-Cmd-S opens its splits; Opt-Cmd-N starts a new
      reminder.

Settled in ticket 12 (`12-quicken-language-and-older-macs.md`):

- [x] **Money columns.** Quicken's checking default is one signed **Amount** column; ours shows
      Payment and Deposit (Charge and Payment on cards). Match whichever he uses.
- [x] **Clr column.** Hidden by default in Quicken and shown only during reconcile; ours is always
      shown. The **Status** column (download and scheduled icons) is shown by default in Quicken
      and missing from ours.
- [x] **Memo, Tags, Transfer, Attachments** columns: whether he shows any of them.
- [x] **Reports he runs.** Quicken's names are Category Summary, Payee Summary, Spending Over Time,
      Net Worth Over Time, Accounts Summary, Last Month / This Month, Tax Schedule. Ours are
      "Spending by category", "Spending by payee", "Income and spending", "Net worth over time" and
      "Transaction list". Quicken 2017 has no standard income-vs-expense report. Ask about **Tax
      Schedule**.

Quicken's words, adopted:

- [x] **Reconcile words.** Quicken: Statement Ending Date, Statement Ending Balance, Next, Clr,
      Finish Now, Save and Finish Later, Add Adjustment. Ours: Statement date, Start reconciling,
      Ticked, Finish later. Quicken also reconciles *inside the register*; ours uses a separate
      view.
- [x] **Bills words.** Quicken's tab is "Bills"; its actions are Mark as paid (Cmd-R) / Skip
      Instance / Edit Series, through the Paid toolbar button or the reminder icon. Ours: "Bills &
      Income", Enter / Skip / Edit.
- [x] **Register toolbar.** Quicken has New, Edit, Split, Delete, Schedule, Paid, Print,
      Reconcile, Columns, Settings. Ours has New, Split, Delete, Schedule, Reconcile, Import file.
- [x] Cmd-R (mark as paid) and Cmd-D (duplicate) are not wired yet; they wait for the bills and
      toolbar decisions above.

Outcome (ticket 12):

- Money columns: kept as two columns, since no minus signs to misread is clearer, with Quicken's
  per-type words (Payment/Deposit, Withdrawal/Deposit, Charge/Payment, …).
- Clr column: kept always visible. The Status column's job (downloaded, not reviewed) is done by
  the row marks and the Status filter's Not Reviewed / Last Downloaded.
- Memo, Tags, Transfer and Attachments columns: not added; Memo stays in the split window.
- Reports: Quicken's names. Our money-in/money-out report stays as "Income vs. Expense". Tax
  Schedule waits until he asks for it.
- Reconcile and Bills: Quicken's words throughout; reconcile stays its own view.
- Toolbar: Edit button added; Cmd-R and Cmd-D wired.
