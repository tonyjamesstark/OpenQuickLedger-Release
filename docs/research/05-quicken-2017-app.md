# 05 - What the Quicken 2017 app itself says

Read 2026-12-12 from a copy of `Quicken 2017.app` (kept in `samples/`, never committed). Version
**4.8.6** (build 48.20336.100), bundle id `com.quicken.Quicken.2017`, minimum macOS 10.10,
x86_64 only. Nothing was run; everything below comes from files inside the bundle:

- the compiled Core Data model, decoded with `tools/qmac_model.py`
- the register column configuration plists
- the menu nib and the other compiled nibs
- the `.strings` tables
- the app's own help book (`Contents/Resources/QuickenHelp.help`)

Tags as in 02: **[V]** read directly from the app; **[I]** inferred.

This settles most of the 2017-schema questions in 02 §1.6 and §7 without the user's file. The
values in his rows (status codes, blob contents, recurrence strings) still need his copy.

## 1. Data file

- **The document is a `.quicken2017` bundle**, not `.quicken`. Backups are `.quicken2017backup`.
  The app also opens `.quicken2016`, `.quicken2015` and `.quickendata` (Essentials) as editors,
  and imports `.qdfm`/`.qdfx` (QM2007), `.qdf`, `.qxf`, `.qmtf`, `.ofx`, `.qfx`, `.mny`, `.csv`.
  [V] `Info.plist` `CFBundleDocumentTypes`.
- **Backups**: File > Save a Backup writes a `.quicken2017backup`. Automatic backup on quit is
  on by default and keeps the 5 newest in an "Automatic Backup" folder (location in
  Preferences > General). [V] help "Backing up data files". This gives Phase 0 a safe source:
  copy the newest automatic backup, and his working file is never opened by us. Whether a backup
  bundle holds the same `data` SQLite file is [U].
- **Password and encryption**: File > Set File Password… (not Settings > Security as in later
  versions). The binary has document encryption with a password-derived key
  (`encryptDocument:withDerivedKey:metadata:`, "Disable Encryption for this Quicken File"). So a
  passworded 2017 file is encrypted, and the user removes the password (File > Set File
  Password… > Remove Password) before making the copy. [V] help pages, binary symbols. Cipher
  details [U]; we do not need them.

## 2. The data model: ModelBundle 22

The current model is `ModelBundle 22` (`PlugIns/ModelBundle.bundle/.../ModelBundle.momd`,
versions 1-22 shipped). `CashFlowModel` and `HoldingsAndBalances` are also present, but their
current versions are empty. Full table and column list:
[`quicken-2017-model.md`](quicken-2017-model.md). [V]

There are 56 entities in 47 tables, plus 3 many-to-many join tables and Core Data's 3 metadata
tables. That makes 53 tables, matching qquery's count for 2017.

Corrections to 02 (which described Quicken 9.3.1, model 88):

| 02 assumed (9.x) | Quicken 2017 (model 22) |
|---|---|
| `ZACCOUNT.ZTYPENAME` string | **No such column.** `ZACCOUNT.ZTYPE` -> `ZACCOUNTTYPE` (`ZNAME`, `ZPARENT` for subtypes, `ZIMPLICITSIGN`). Type names match `AccountTypes.plist`: `CHECKING`, `SAVINGS`, `MONEYMRKT`, `CREDITCARD`, `CREDITLINE`, `CASH`, `ASSET`, `LIABILITY`, plus the loan and investment types. |
| `ZACCOUNT.ZCLOSED`, `ZACCOUNTGROUP` | **Neither exists.** There is `ZACTIVE`, `ZUSEDINREPORTS`, and the transformable `ZFILTERS`. How the sidebar's hidden and closed states are stored is [U]: check on his file. |
| `ZRECONCILERECORD`, `ZRECONCILEDTRANSACTION` (reconcile history) | **Not in 2017.** Reconcile state is one archived dictionary per account in `ZACCOUNT.ZRECONCILEINFO`. Its binary keys: `StartDate`, `EndDate`, `StartBalance`, `EndBalance`, `LastReconciledDate`, `InProgress`, `SetupFinished`, `LastReconcileFinished`, `PaperBalancePreference`. **Only the last or in-progress reconcile is kept, so there is no statement history to import.** Per-transaction state is `ZTRANSACTION.ZRECONCILESTATUS` (plus `ZUSERSTATUSOVERRIDE`). |
| `ZRECURRENCEJSON`, `ZSCHEDULEADJUSTMENTENTRY`, `ZEDITBEFOREMARKINGASPAID` | **None exist.** Schedules: `SmartCashFlowTransaction` rows in `ZTRANSACTION` (`ZAUTOPOST`, `ZRECURRENCEEND` (archived `RecurrenceEnd`: end date or occurrence count), `ZSCRIPTEDENDDATE`, `ZSCRIPTEDENDCOUNT`, `ZLOANACCOUNT`), each with `ZSCHEDULEENTRY` rows whose `ZPATTERN` is an **iCalendar RRULE** string (libical; the binary has `FREQ=MONTHLY;INTERVAL=1;BYMONTHDAY=%ld` and similar). Parse with an RRULE library, not a custom JSON reader. |
| `ZQUICKFILLRULE`, `ZRENAMINGRULE` | **Not in 2017.** Payee autofill comes from earlier transactions. Renaming rules are [U], probably absent. |
| `ZBUDGET` | `Budget` is a subentity of `GenericComponent`, so it lives in `ZGENERICCOMPONENT`. `ZBUDGETLINEITEM` has `ZPERIOD`, `ZROLLOVER`, `ZSUMMARIZE`. `ZBUDGETTARGET` has `ZEFFECTIVEDATEINT` (not `...NUM`), `ZPERIOD`, `ZROLLOVERRESETAMT`. |
| `ZATTACHMENT.ZACCOUNT`, `ZNOTES` | Only `ZTRANSACTION`, `ZORIGINALFILEPATH`, `ZSTOREDFILEPATH`, `ZCLOUDURI`, `ZOTHERINFORMATION`. The files sit inside the bundle at `ZSTOREDFILEPATH` [I]. |
| `ZTAXREFUS`/`ZTAXREFCA` on categories | `ZTAXREF`, `ZTAXCOPYNUM`, `ZTAXRELATED`, `ZTAXREFDESCRIPTION` on `CashFlowTag`; also a `ZTAXLINEITEM` table. |

Unchanged from 02, and confirmed:

- **Splits**: `ZCASHFLOWTRANSACTIONENTRY` has `ZPARENT`, `ZCATEGORYTAG`, `ZAMOUNT`, `ZNOTE`,
  `ZTRANSFER` (string), `ZSEQUENCENUMBER`, user tags via a join table.
- **Transactions**: `ZTRANSACTION` has `ZENTEREDDATE`, `ZPOSTEDDATE`, `ZAMOUNT`, `ZNOTE`,
  `ZTYPE`, `ZTARGETACCOUNT`, `ZSENDACCOUNT`, `ZDELETIONCOUNT`, `ZQUICKENID`, `ZGUID`.
- **Single-table inheritance**: `CashFlowTransaction`, `SmartCashFlowTransaction` and
  `InvestmentTransaction` share `ZTRANSACTION`; `CategoryTag`, `UserTag` and `AccountTag` share
  `ZTAG`.
- **Payees**: in `ZUSERPAYEE`.
- **Amounts**: Core Data `Decimal`. **Dates**: Core Data `Date`.
- `ZTRANSACTION` also has, new to us: `ZCHECKNUMBER` (string, on `CashFlowTransaction`), `ZFLAG`,
  `ZACTION` -> `ZCASHFLOWACTION`, `ZFIPAYEE`, `ZFINOTE`, `ZREFERENCE`, `ZMATCHED`,
  `ZMATCHSOURCE`, `ZEXCLUDEFROMREPORTS`, `ZLOCKED`, `ZPLACEHOLDERTARGETAMOUNT`/`DATE`.
- `ZACCOUNT.ZOPENINGBALANCEPLACEHOLDER` -> `ZTRANSACTION`: the opening balance is a
  transaction ("Opening balance adjustment").
- Transformable columns (`ZRECONCILEINFO`, `ZFILTERS`, `ZRECURRENCEEND`, `ZPARAMETERS`,
  `ZCHECKPROPERTIES`, …) are NSKeyedArchiver binary plists. Python reads them with `plistlib`;
  in Rust the `plist` crate reads the container, and the keyed-archive object graph needs a small
  decoder of our own.

## 3. Register (what the user sees by default)

Default visible columns, from `AccountTypes.plist` [V]. Column names in brackets are the
labels Quicken uses when the user switches on the two-column money layout.

| Account type | Default columns |
|---|---|
| Checking | Status, Date, Check #, Payee, Category, Attachments, **Amount**, Balance |
| Savings, money market | Status, Date, Payee, Category, Attachments, Amount, Balance (two-column: Withdrawal/Payment, Deposit) |
| Credit card | Status, Date, Payee, Category, Attachments, Amount, Balance (two-column: **Charge**, **Payment**) |
| Cash | the same (two-column: Spend, Receive) |
| Asset / liability | Status, Date, Payee, Category, Attachments, Decrease/Increase, Balance |

- **By default the money is one signed Amount column.** Payment/Deposit columns exist but are
  hidden.
- **The Clr column is hidden by default.** Reconcile shows it, and hides it again on finishing.
- **The Status column is not the cleared state.** It shows download and scheduled icons:
  "Status of downloaded or scheduled transactions".
- Other optional columns: Memo/Notes, Tags, Transfer (a separate column from Category),
  Entered, Posted, Modified, Reference, FI Payee, Match Status.
- Users can show and hide columns per account (the Columns button, or Control-click a header),
  so **his screenshots decide** what he actually sees.
- **Toolbar along the bottom**: New, Edit, Split, Delete, Schedule, Paid, Print, Reconcile,
  Columns, Settings. [V] help "Learning about the Quicken window", `actionbar_*` images.
- **Status filter menu**: Any Status, Uncleared, Uncategorized, Untagged, Last Downloaded,
  Not Reviewed. [V] nib.

## 4. Keyboard

From the main menu nib and the help page "Keyboard Shortcuts" [V]:

| Keys | Action |
|---|---|
| ⌘N | New transaction |
| ⌥⌘N | New scheduled transaction |
| ⌘E | Edit transaction |
| ⌘D | Duplicate transaction |
| ⌘R | Mark as paid (scheduled transaction) |
| ⇧⌘N | Add split |
| ⇧⌘⌫ | Delete split (the help page misprints it as ⇧⌘N) |
| ⌥⌘S | Show splits |
| ⌫ | Delete transaction (⌘⌫ in the menu) |
| ⌘J | Write check |
| ⇧⌘H | Add attachment |
| ⌘I | Get info |
| ⇧⌘I | Inspector |
| ⌥⌘E | Show details |
| ⇧⌘E / ⇧⌘C / ⇧⌘T | Payees / Categories / Tags |
| ⌘F, ⌘G | Find, Find next |
| ⌃O | Open register in new window |

**Reconcile has no shortcut.** It is Accounts > Reconcile Account… or the toolbar button. ⌘L
in 03 and the spec came from later versions.

**Date keys**:

| Key | Date |
|---|---|
| T | today |
| + / − | a day forward / back |
| . or > / , or < | 7 days forward / back |
| W / K | first / last day of the week |
| M / H | first / last day of the month |
| Y / R | first / last day of the year |

Pressing one of W, K, M, H, Y or R again moves on by a whole period.

## 5. Reconcile (2017 behaviour)

From the help pages "Using Reconcile" and "What's New in Reconcile" [V]:

- Reconcile happens **inside the register**, not in a separate window. Click the Reconcile icon
  or choose Accounts > Reconcile Account…; the register then shows the Clr column.
- **Step 1**: either "Use Online Balance", or a paper statement. For a paper statement the user
  edits **Statement Ending Date** and types **Statement Ending Balance**. The starting balance
  is computed as the sum of reconciled transactions and is not normally edited. Then **Next**.
- **Step 2**: tick the Clr checkbox on matching transactions; downloaded ones come pre-ticked.
  When the difference is 0, click **Finish Now**. If it is not 0, a sheet offers **Save and
  Finish Later**, **Add Adjustment** (the payee becomes "Reconcile adjustment"), or Cancel.
- There is also a "Start fresh: mark transactions before ⟨date⟩ as reconciled" option.
- Running total = sum of reconciled + cleared transactions. This changed in 2016 v3.5; before
  that the user typed the starting balance.

## 6. Bills

- The feature bar tab is called **Bills** (help also says "Bill & Income Reminders"). It lists
  scheduled and future-dated transactions like a register, with a filter bar, plus a **Cash
  Flow graph** of projected balances per account.
- **Acting on a reminder**: click its reminder icon in the register, or select it and click
  **Paid** (⌘R). The chooser offers **Mark as paid**, **Skip Instance** and **Edit Series**.
  Online bill pay adds Pay Now and Pay on next update. [V] `EditSchedTransChooserWindow` nib.
- **Repeat editor**: Every N week(s) on a weekday; Every N month(s) on the Nth or last day, with
  "and the" for a second day; Every N year(s) on a month and day. [V] `ScheduledView` nib.
- **Downloads**: a downloaded transaction that matches a reminder (same amount, date in range)
  marks it paid automatically ("Matched (Auto)").

## 7. Reports

Built-in reports in 2017 [V] help "Learning about reports", report `.xslt` files:

- **Standard**: Accounts Summary; Category Summary (CSV export); Payee Summary; Spending Over
  Time; Net Worth Over Time; Last Month / This Month; Spending Cloud (Tag Cloud); **Tax
  Schedule** (CSV and TurboTax export; Schedules A-D by default).
- **Also present**: Category Detail, Payee Detail, Tag Detail, Transaction Detail, Budget,
  Scorecard, Category Explorer.
- **Custom**: Comparison (two periods), Summary (by category, payee or tag, by interval),
  Transaction (by category, payee, tag, account or date).

So "income vs expense" is not a 2017 standard report. Its nearest equivalents are a Comparison
or Summary report, or the Home tab's Net Income chart. The **Tax Schedule** report matters if
he uses Quicken for taxes (an open Phase 0 question).

## 8. Sidebar

- **Top**: All Transactions; Update, Add Account and sidebar-options buttons.
- **Banking**: subheaders Checking, Savings, Credit Card, Cash.
- **Investing** and **Property & Debt** follow; net worth sits at the bottom.
- The feature bar along the top has Home, Reports, Budget, Bills, Calendars and, with mobile
  sync, Alerts.
- Double-clicking a sidebar item opens it in its own window.

[V] help "Learning about the Quicken window".
