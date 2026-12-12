# 12: Quicken 2017's words, and older and newer Macs

**What to build:** No screenshots are coming. Settle ticket 10 from the Quicken 2017 app itself
(`docs/research/05-quicken-2017-app.md`): use Quicken's words everywhere, and keep a difference
in our UI only where it is a clear improvement for the user. Run on Macs as old as Quicken
2017's realistic hosts, and natively on new ones (ADR 0001, amended).

**Status:** done

## Decisions

- **Quicken's words** for screen names, buttons, columns, reports and filters:
  - Bills, not "Bills & Income"
  - Mark as Paid / Skip
  - Statement Ending Date / Statement Ending Balance / Start Reconciling / Clr / Finish Now /
    Save and Finish Later / Add Adjustment
  - Category Summary, Payee Summary, Net Worth Over Time, Transaction Detail
  - Any Status / Uncleared / Last Downloaded / Not Reviewed
- **Kept as improvements over Quicken's defaults:**
  - Separate money-out and money-in columns rather than one signed Amount, with no minus signs
    to misread. The headers use Quicken's per-type words: Payment/Deposit (checking),
    Withdrawal/Deposit (savings), Charge/Payment (cards), Spend/Receive (cash),
    Decrease/Increase (assets), Increase/Decrease (liabilities).
  - The Clr column is always shown, so cleared state is visible without starting reconcile.
  - Reconcile as its own focused view instead of a mode inside the register.
  - Our money-in, money-out report stays; it takes Quicken's phrase "Income vs. Expense".
- **Shortcuts added:** Cmd-D duplicate, Cmd-R Mark as Paid (Bills), and an Edit button on the
  register toolbar (Quicken's toolbar has one).
- **Older Macs:** superseded the same day. The developer set the floor at macOS 26 Tahoe, the
  last release for Intel Macs (ADR 0001), so the `<dialog>` shim, CSS fallbacks and too-old
  message were removed again. Only the `Array.at` replacements remain; they are harmless.

## Tasks

- [x] Sidebar, register, filters and toolbar words; Edit button; Cmd-D
- [x] Bills words; Cmd-R
- [x] Reconcile words
- [x] Report names
- [x] ~~Old-WebKit fallbacks and the too-old message~~ (removed: minimum is now macOS 26)
- [x] Walkthrough checks updated; all pass in WebKit
- [x] ADR 0001, PLAN, PRODUCT/DESIGN/spec and ticket 10 updated; checker defaults to macOS 26.0
