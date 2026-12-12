# Quicken 2017 for Mac: features and UI inventory

> **2026-12-12:** the 2017 app bundle and its help book have since been read; see `05-quicken-2017-app.md`. It overrides the [M] items here. Corrections: reconcile has no ⌘L; the date keys also include `.` `,` `w` `k` `m` `h` `y` `r`; the checking register's default is one Amount column with Clr hidden; the reminder actions are Mark as paid / Skip Instance / Edit Series.

Researched 2026-12-10. Confidence tags: [V] verified from a fetched source this session; [M] from memory of the product (not re-verified, check against screenshots or a running copy before treating as spec); [?] uncertain.

Many official sources (quicken.com support, web.archive.org, thecollegeinvestor.com) returned 403 or were not fetched. Treat the [M] items as a hypothesis list. Best next step: get a copy of Quicken 2017 Mac (or the user's actual screens) and screenshot every view.

## Verification pass 2026-12-10 (second round)
INFERENCE FLAG: the info.quicken.com/mac help pages below describe the CURRENT Quicken Classic for Mac, not 2017 specifically. Quicken 2018+ kept the 2017 layout largely intact, but items marked [V-current] are verified for current Classic and presumed (not proven) for 2017. Screenshots/YouTube were not reachable via text fetch; no pixel-level layout was verified.
Corrections to the first draft:
- WRONG: "downloaded transactions are reviewed and accepted". Mac has NO Review/Accept (Compare to Register) workflow; downloads go straight into the register (S9, S12, community thread 317 votes asking to restore it). See rewritten online-banking section.
- WRONG: Cmd-R = reconcile. Reconcile is Cmd-L; Cmd-R is Mark as paid (S10).
- Register action bar is a bottom Register Toolbar (New, Edit, Split, Delete, Schedule, Paid, Print, Reconcile, Columns, Settings); filter bar is at the top (S11, S13).
- Sidebar groups verified (S14). Top-level sections are Dashboard, Reports, Budget, Bills & Income, Calendars (S11), not Spending/Investing tabs.
- Transaction inspector exists: Shift-Cmd-I (S10).
- Reconcile first step is choose online vs statement balance (S15).
New sources:
- S9 https://info.quicken.com/mac/downloading-transactions
- S10 https://info.quicken.com/mac/keyboard-shortcuts
- S11 https://info.quicken.com/mac/learning-about-the-quicken-window
- S12 https://community.quicken.com/discussion/comment/17973991/ (Restore Transactions Downloading Acceptance and Matching workflow to Quicken Mac, 317 votes; snippet)
- S13 https://info.quicken.com/mac/using-registers
- S14 https://info.quicken.com/mac/the-quicken-sidebar
- S15 https://info.quicken.com/mac/using-reconcile
- S16 https://info.quicken.com/mac/list-of-register-columns
- S17 https://info.quicken.com/mac/split-transactions (search snippet only)

Sources actually read (first round):
- S1 https://machow2.com/review-quicken-2017-for-mac/ (review, 2017; updates 4.3 and 4.4.1)
- S2 https://tidbits.com/?p=17826 (Quicken 2018 Mac, 5.5.4; lists features dropped from 2007)
- S3 https://community.quicken.com/discussion/7900359/still-no-memorized-payees-on-mac (search snippet only: payee memorization)
- S4 https://community.quicken.com/discussion/7892998/quicken-2017-for-mac-reconcile-function (snippet: reconcile Next button)
- S5 https://community.quicken.com/discussion/7227562 (snippet: Mac lacks Windows feature parity)
- S6 https://community.quicken.com/discussion/7937167/investment-reports-and-graphs-for-quicken-mac-become-equivalent-to-the-windows-version (snippet: investment reports gap)
- S7 https://community.quicken.com/discussion/7867216/cant-change-the-name-of-the-payee-on-a-transaction , https://community.quicken.com/discussion/7924657/what-happens-when-i-delete-a-payee-q-mac (snippets: payee behaviour)
- S8 https://community.quicken.com/discussion/comment/17928827/ (Quicken for Mac 2017 v4.2.1 release thread)

## 1. Window layout

### Main window [V-current: S11, S14; rest M]
- Verified (S11): main window sections are Dashboard (cards), Reports, Budget (default from prior 12 months), Bills & Income (upcoming bills checklist, scheduled income, cash flow chart), Calendars (daily transactions and balances). A Feature Bar shows an Alerts tab if mobile/web sync is on. Each register has a Register Toolbar at its BOTTOM: New, Edit, Split, Delete, Schedule, Paid, Print, Reconcile, Columns, Settings. Filter bar at the TOP of every register: date, transaction type, Status filters, search field (searches visible columns), Reset/Clear Filters.
- Verified sidebar (S14): top has Update Online Accounts icon and Add Account. Groups: All Transactions; Banking (subgroups Cash, Savings, Credit Card [sic per page]); Investing (subgroups Brokerage, Retirement, Education; Portfolio and Transactions views); Property & Debt (Property, Debt; net value). Net worth total at bottom. Balances configurable in Settings > Sidebar: Today's, Projected or Online, per account/group/subgroup/total, with or without cents. Hidden accounts not shown; Closed accounts stay visible but accept no entries; Separate accounts in own section at bottom. Clicking a group header opens a combined view. Account reordering contested (community says limited to sub-groups).
- Original [M] description follows; where it conflicts with the above, the above wins.
- One main window, macOS-style, with a left **sidebar** and a content pane. S1: the 2017 interface was made "consistent with the Windows interface"; customisation (drag/resize) is limited.
- **Toolbar** across the top: Back/Forward, a view switcher, and action buttons (Add Account, Update/One Step Update, Reports, Bill Pay/Mobile). A **search box** sits at the right of the toolbar.
- **Top tabs / sidebar sections** [M]: Home (S1: gathers checking, savings, credit cards, investments, retirement, loans on one view), Spending, Bills & Income (Bills), Investing (Portfolio), Reports, Budgets/Planning. Names vary by edition; treat as approximate. In 2017 the main areas appear as sidebar entries plus a tab strip: Spending, Bills, Investing, Reports, Planning [?].
- **Sidebar account list**, grouped by type with a collapsible heading and a running balance per account and per group:
  - Banking (checking, savings, cash)
  - Credit Cards
  - Investing (brokerage, IRA, 401(k), 529, other)
  - Property & Debt (asset, house, vehicle, loans, mortgage)
  - Other / Hidden / Closed (closed accounts hidden by default, shown on request)
  - Net total at the bottom [M]
- A blue dot beside an account marks new downloaded transactions (added in 4.4.1, S1).
- Double-click an account to open its **register** in the content pane; accounts can also open in separate windows [M].

### Register [M]
- [V-current, S16] 28 available columns; defaults on: Amount, Attachments, Balance, Category, Check #, Payee, Status (plus business columns Billable/Business/Client). Optional: Payment, Deposit (instead of single Amount), Clr, Tags, Memo/Notes, Transfer, Match Status, Posted, Entered, Modified, FITID, Quicken Name, Reference, Statement Payee/Amount/Memo, Action (investments). Status shows uncleared/cleared/reconciled. Columns via Columns icon, View > Columns or Control-click header; per-register; click header to sort (S13). Balance can be Today's, Projected or Online (S13). Double-click a row to edit (S13).
- Earlier [M] version: **Date | Check # | Payee | Category | Tags | Payment | Deposit | Balance** plus cleared column (blank / `c` / `R`).
- Credit card register: Charge / Payment instead of Payment / Deposit.
- Investment register: Date, Action, Security, Shares, Price, Commission, Amount, Cash balance.
- Blank row at the bottom for a new transaction; Tab moves between fields; Return/Enter saves.
- Future-dated and scheduled items shown in a distinct region/style below the current balance [?].
- Running balance column; a summary bar showing Ending Balance / Cleared / Today [M].
- Register can be sorted by clicking column headers [M].

### Inline editing and the transaction detail pane [M]
- Click any cell to edit in place. Selecting a row reveals buttons (Save, Cancel, Split, Delete/More). Enter saves.
- The Mac app has a **transaction detail/inspector** section expanding below the selected row: Memo, Notes, Tags, Attachments, Check number, plus the Split editor [?: exact layout].
- [V-current, S10, S17] Transaction inspector: Shift-Cmd-I; Show details Opt-Cmd-E; attachments Opt-Cmd-A; Edit Details button on a selected row has a Splits tab.
- Update 4.4.1 added an option to turn off automatic opening of splits in registers and reconcile (S1), implying splits open automatically inline when a split transaction is selected.

### Split transactions [M]
- [V-current, S17 snippet] Split button on the row, Split icon in the register toolbar, or Opt-Cmd-S; add line with + or Shift-Cmd-N, delete Shift-Cmd-Delete; up to 250 lines; leftover amount shown with Adjust (change total) or Allocate (spread). Original [M]: a Split button on the transaction opens split lines inline (category, tag, memo, amount per line). Remaining amount to allocate is shown; unassigned amount is flagged. "Split" is shown in the Category cell for a split transaction.

### Transfers [M]
- Enter the target account in the Category field (shown as `[Savings]`) to create a transfer; the matching transaction appears in the other account. Editing one side updates the other. Credit card payments are transfers (S Quicken community thread "Cleaning up credit card payments/transfers").

### Filter, search, date range [M]
- Per-register filter/search bar at the top (text search plus filter by status, date). Global search in the toolbar.
- Reports and spending views have a date-range popup (This Month, Last Month, YTD, Last 12 Months, Custom).

### Multi-window [M]
- Registers and reports can open in separate windows (Window menu lists them); Cmd-W closes.

### Keyboard shortcuts [V-current, S10]
Official list (current Classic Mac; 2017 presumed similar):
- Cmd-, preferences; Shift-Cmd-P page setup; Cmd-O open; Cmd-W close file; Cmd-P print; Cmd-Z/Shift-Cmd-Z undo/redo; Cmd-A select all; Cmd-F find, Cmd-G next, Shift-Cmd-G previous; Ctrl-O open register in new window.
- Cmd-U update selected online account; Shift-Cmd-U update all; Ctrl-S sync to mobile; Shift-Cmd-S account status; Cmd-0/Cmd-+/Cmd-- register text size.
- Cmd-L reconcile; Cmd-T go to today.
- Go to: Shift-Cmd-E Payees & Rules; Shift-Cmd-T Tags; Shift-Cmd-C Categories; Shift-Cmd-A Actions; Shift-Cmd-R Securities.
- Transactions: Cmd-N new; Opt-Cmd-N new scheduled; Cmd-E edit; Cmd-D duplicate; Delete key deletes; Cmd-R mark as paid; Shift-Cmd-N add split; Shift-Cmd-Delete delete split; Opt-Cmd-S show splits; Cmd-J write check; Cmd-Y save QuickFill rule; Shift-Cmd-I inspector; Tab/Shift-Tab next/previous field; Shift-Cmd-H add attachment.
- Date field keys: t today; +/= and - one day; > or . and < or , seven days; w/k first/last day of week; m/h month; y/r year (repeat to move further). Same keys work in the Reconcile Ending Date field (S15). Community: "/" moves between month/day/year parts.
- Note: Cmd-J "write check" confirms check printing exists.

### Auto-fill / memorized payees [V partly]
- S3, S7: Quicken for Mac has **no separate memorized-payee table**; every transaction effectively acts as a memorized one. Typing the first characters of a payee suggests earlier payees, and selecting one fills category, amount, memo from the last matching transaction.
- Payees and rules are managed in **Window > Payees & Rules** (Payees, Renaming Rules/QuickFill).
- A payee in use by transactions cannot be deleted (S7).
- Payee memorization can be turned off in Preferences (thread 7921802).

## 2. Feature inventory by area

### Accounts [M]
- Types: Checking, Savings, Cash, Credit Card, Investment (brokerage, IRA, 401(k)/403(b), 529, other), Asset (house, vehicle, other), Liability/Loan (mortgage, auto, other).
- Add Account wizard: pick type, institution (online) or manual, name, opening balance and as-of date, optional statement ending date/balance.
- Account Details dialog: name, type, institution, account number, routing, notes, credit limit, interest rate, tax-deferred flag, "Keep in sidebar" / hide in lists, close account.
- Closed/hidden accounts leave the sidebar but keep history; can be reopened.

### Transactions [M]
- Entry in register or by download. Fields: date, payee, category, tags, amount, memo, check number, notes, attachments.
- QuickFill on payee as above; **renaming rules** clean up downloaded payee names (S7 thread: a 2018 forum post said Mac could not create renaming rules; later versions did; for 2017 assume limited) [?].
- **Categorization rules** are weak/absent on Mac relative to Windows [?].
- **Recurring/scheduled** via Bills & Income reminders (below).
- **Attachments**: images/PDFs attached to a transaction (paperclip) [M].

### Reconcile [V-current, S15]
- Start: select account in sidebar, click Reconcile in the register toolbar (or Accounts > Reconcile Account, Cmd-L).
- Step 1: choose Use online balance (shows the balance and last update date) or Use statement balance with fields Prior Balance (optional), Ending Balance, Ending Date. A "Previous Reconciliation" panel shows the last result. Next.
- Step 2: header shows Statement Ending Balance, Difference, Quicken Balance; summary bar counts cleared deposits/payments and uncleared amount; list of transactions to clear; buttons Mark all as Cleared / Uncleared, Edit, New, Adjustment, History, Finish / Finish Later.
- Finish at Difference 0 marks reconciled (R). Finish with non-zero difference offers Finish Later or Add Adjustment (payee "Reconcile Adjustment"). No re-reconcile; undo by unreconciling transactions manually (community).
- Auto-Reconcile exists for online accounts (notify only on discrepancies, or review before saving). 2017 had no auto-reconcile (S1), so skip it.
- Earlier [M] draft (two lists Payments/Deposits, c to R) was broadly right but unverified.

### Categories and tags [M]
- Hierarchical categories (parent:child), income and expense types, tax-line assignment. Category list editor: add/edit/delete, drag to reorganise, show hidden, merge by deleting with "reassign to" option.
- Tags are free-form labels on transactions, listed in a Tags list; tag reports exist (S1: Category and Tag Summary).

### Payees list [V partly]
- Window > Payees & Rules; rename, delete if unused, see transaction count (S7).

### Bills & Income reminders [M]
- Create reminder: payee, amount, category, account, frequency (once, weekly, monthly, etc.), next due, "enter automatically" vs "remind me" days ahead.
- Bills view: calendar and list of upcoming/overdue; per item Enter (records transaction), Skip, Edit.
- Quicken Bill Pay (Metavante), $9.99/month for 20 payments (S1); Premier included free in 2018 (S2).

### Budgets [V partly, S1]
- 2017 Mac: 12-month budgets (added in 4.3 with printing), suggested budget from spending history that can be edited, progress tracking through the year, visible on mobile app. Lacks several Windows budgeting features (S1).

### Reports [V partly, S1]
- Listed in S1: Account Summary, Cash Flow / Projected Balance, Category and Tag Summary, year-over-year comparisons, Net Income, Net Worth Over Time, Payee, Spending Cloud, Spending Over Time, Tax Schedule A-D reports.
- Also [M]: Transaction report, Income & Expense, Investment Performance, Portfolio Value, Capital Gains (Schedule D, S1), Investment Income.
- Customization: date range, accounts, categories, payees, tags, text match; saved reports; drill-down from any number to its transactions; Total column on summaries; export or copy to spreadsheet; print; PDF via macOS Print dialog (S1, [M]). Charts (bar, pie) and tabular views toggle.
- Missing (S1): basic Profit & Loss and Balance Sheet, IRR/ROI, allocation views.

### Investments [V partly, S1, S2]
- Portfolio view: holdings with shares, price, market value, cost basis, gain/loss; "Portfolio time machine" for statement-date views (S1).
- Actions [M]: Buy, Sell, Dividend, Reinvest Dividend, Interest, Stock Split, Shares In, Shares Out, Return of Capital, Add/Remove shares, Cash in/out.
- Lots, cost basis, realized gains, Schedule D (S1). Explicit lot assignments do not carry over from 2007 (S2). Stock options not supported (S6 area community thread).
- Quotes downloaded online; securities list editable; securities watch list dropped (S2).

### Property & Debt, loans, net worth [M, S1, S2]
- Asset and liability accounts with manual valuations. No loan amortization schedules (S1, S2). Net worth shown in sidebar totals and the Net Worth Over Time report.

### Printing checks [V partly]
- Mac supports check printing, but fonts are limited to Arial 10pt (S2 comments). Verify standard check forms supported (voucher/wallet) [?].

### Password protection, backups [M, S1]
- File password and optional encryption via file Properties/Password. Automatic backups were added in update 4.4.1 (S1; S1 contradicts itself elsewhere). Manual Backup/Restore from File menu. 2018 added 5 GB Dropbox for backups (S2).

### File menu [M]
- New, Open, Open Recent, Close, Save/Backup/Restore, Import (QIF, QFX/OFX Web Connect, QXF, Quicken 2007/Windows data), Export (QIF), Print, Page Setup. QIF import bugs fixed in 5.5.4 (S2); Windows data import drops loan schedules, home inventory, rental/business data (S1).

### Online banking [V-current, S9, S12]
- Connection types: Express Web Connect, Direct Connect, Web Connect (.QFX via File > Import > Bank or Brokerage File (OFX, QFX)); about 14,500 institutions (S1). Banks give about 90 days of history (S9).
- Update: Update Accounts icon at top of sidebar or Update All Online Accounts (Shift-Cmd-U). A Connectivity Status window lists results and a Needs Attention panel.
- There is NO accept/review step on Mac. Downloaded transactions land directly in the register. Status column symbols: blue dot = downloaded, not matched; blue pencil = downloaded and auto-matched to a manual entry. Filter bar Status filters: Last Downloaded, Not Reviewed (review is optional). Optional columns Match Status, FITID.
- Matching: same date and amount as a manual entry merges them, keeping the manual payee/category/memo/tags; scheduled bills with matching amount and similar date are marked paid automatically. Unmatched pairs can be dragged onto each other to match.
- Design implication: do not build a Windows-style Downloaded Transactions accept dialog for "familiar" feel; users asked Quicken to add it (317-vote thread). It is arguably a better UX for the user, so treat it as optional.

### Mobile companion [V partly, S1]
- Quicken mobile app syncs via Quicken cloud; shows budgets, spending and holdings (S1).

### Preferences [M]
- General (startup, date format), Register (columns, fonts, auto-open splits), QuickFill/memorization, Reminders, Alerts, Downloads, Security/password, Backup, Reports defaults.

## 3. What Mac lacked vs Windows (don't over-build)
V (S1, S2, S5, S6): debt reduction and savings plans, portfolio analysis, investment tax analysis, loan amortization schedules, forecasting, explicit lot management, multi-currency, parts of budgeting, QuickMath, Profit and Loss / Balance Sheet reports, IRR/ROI/allocation reports, automatic reconciliation, automatic linking of online bills, automatic home value updates, stock options, home inventory, rental/business (Schedule C/E) features, securities watch list, custom investment reports and graphs, H&B (Home & Business) edition. Paycheck wizard was a requested feature (community thread 7348688). Limited UI customization.

## 4. MVP for the user (opinionated)
Must have:
1. Sidebar with grouped accounts and balances; click opens register.
2. Register with Date, Num, Payee, Category, Memo, Payment/Deposit, Balance, cleared c/R; inline edit; blank new-transaction row; payee autofill (last-used category and amount); transfers via Category; split transactions.
3. Reconcile: statement date/balance dialog, checkbox lists, difference, finish.
4. Import QFX/OFX/QIF, auto-matching against manual entries (same date+amount) and a Not Reviewed filter; Quicken Mac itself had no accept step. Also import his existing Quicken data (QIF export or QDF) if reachable.
5. Bills and income reminders with Enter/Skip and a due-soon list.
6. Reports: Spending by category, Spending by payee, Income and expense, Net worth over time, Transaction report; print/PDF and CSV export.
7. Category editor with merge; payees list.
8. Backup/restore and a file password.
9. Check printing if he writes checks (confirm).

Should have: tags, attachments, simple annual budget, basic investment account (holdings, buy/sell/dividend, manual prices) for retirement accounts, loans with manual balance.

Nice-to-have/defer: online aggregation (Express/Direct Connect), bill pay, mobile app, tax schedules, lots/cost basis, capital gains, quote download, categorization rules, multi-window polish.

## Open questions for the user
Does he write paper checks? Which institutions and how does he download (Direct Connect, Web Connect)? Does he use budgets, Bill Pay, or Quicken mobile? Which reports does he print for taxes? Ask for screenshots of his daily screens.
