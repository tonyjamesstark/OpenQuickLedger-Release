# 06: Reports

**What to build:** Report list and the five core reports (spending by category, spending by payee, income vs expense, net worth over time, transaction list) with date range and account pickers, table plus chart, and a print/PDF layout.

**Blocked by:** 02

**Status:** done

- [x] User stories 19–21 walkable (`ui/checks/reports-walkthrough.js`, 34 checks); every total is cross-checked against a sum taken straight from the account data
- [x] Report list shows this year's figure for each report, so the list answers a question before anything is opened
- [x] Date range: this month, last month, this year, last year, last 12 months, custom (date keys work; a bad date is refused in plain words). Accounts: all, a group, or one account
- [x] Spending reports leave out transfers and count split lines by their own category; parents with child rows; click a row to see its transactions, Back returns focus to that row
- [x] Print stylesheet: sidebar, filters and toolbar hidden, a "printed on" header; category, payee, income/spending and net worth each print on one Letter page (checked by counting PDF pages from Chromium)
- [x] Charts keep one fixed scale across months (the walkthrough measures every bar against the axis); the net worth line does not start at zero, and says so under the chart
- [x] Both looks at 1280x800 and 1920x1080 (`.impeccable/review/06/`); detector clean on the list and on snapshots of two report views

## Sample data

`ui/history.js` adds Jan 2025 to Nov 2026 of invented, repeatable history (seeded) to checking, savings, Visa and the mortgage. Opening balances move back by the history's total, so today's balances are unchanged.

## Also changed app-wide

- The register opens scrolled to the latest rows.
- The sidebar marks the open view (`aria-current`); accounts count as open while reconciling.
- Bills show the year on due dates outside this year.

## Follow-ups

- No saved or customised reports (Quicken's "Save report" and column picker). Wait for ticket 10 to see which ones the user actually keeps.
- No export to CSV or spreadsheet; Print covers PDF.
- Long transaction lists print across pages without a running total per page.
