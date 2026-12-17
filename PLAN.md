# Plan: life after Quicken 2017 for Mac

Goal: the user keeps the Quicken 2017 workflow and all of his history, at minimal cost and with minimal
relearning, on a Mac that will keep getting macOS updates.

Research, with sources and confidence tags: `docs/research/01-alternatives.md`,
`02-data-format.md`, `03-features-and-ui.md`, `04-connectivity-and-stack.md`, and
`05-quicken-2017-app.md`, which is read from the Quicken 2017 app bundle itself and overrides 02 and 03
where they differ.

## Decided (2026-12-10)

- **Why now:** this is preparation for macOS 28 dropping Rosetta (expected autumn 2027).
  Quicken 2017 still serves him until then.
- **No subscription**, so option B (Quicken Classic) is out.
- **His use:** mostly Bills (bill and income reminders), reports, and credit card reconciliation.
- **Not needed:** check printing.
- **Banks:** mostly Bank of America. BofA dropped Direct Connect in 2025-12, so data arrives as
  QFX/CSV files downloaded from its website.
- **Investments:** brokerage accounts exist elsewhere, probably not tracked in Quicken. The reader
  still preserves any investment data it finds; the app does not build investment features
  until a need shows.
- **No Apple signing or notarization.** He clears Gatekeeper's "Open Anyway" once per
  install, with help.
- **GPL is fine:** the project can be GPL-3, so GPL libraries such as `ofxtools` may ship.
- **Builds:** GitHub Actions builds the universal Mac app on every push to `main`
  (`.github/workflows/mac-build.yml`), checks it, and launches it on an Apple Silicon and an
  Intel runner. The developer's Mac laptop can still build by hand. Linux builds the same app
  for development (`cargo build` in `src-tauri/`).
- **Native on every current Mac** (ADR 0001): one universal binary (Apple Silicon and Intel),
  ad-hoc signed, minimum macOS 26 Tahoe (the last for Intel), never needing Rosetta. `tools/check_mac_app.py` gates each
  build.

## 1. What actually broke

- Quicken 2017's online services (downloads, bill pay, updates) ended **2020-04-30**. The app
  itself keeps running offline and nothing locks the data file. (01, excerpt-level source)
- It is a 64-bit Intel app. On Apple Silicon it runs under Rosetta 2. There are reports of it
  working on Sonoma and Sequoia, but none yet for macOS 26 Tahoe.
- Apple keeps full Rosetta through macOS 27. With **macOS 28 (expected autumn 2027)** only a
  gaming subset remains, so Quicken 2017 stops launching then. That is the hard deadline.
- The only product that opens the 2017 file directly is **Quicken Classic for Mac**
  (subscription, about $50–100 a year). Nothing else reads its file (a `.quicken2017` bundle in 2017). Quicken 2017 exports only
  QMTF, QXF and CSV, with no QIF, and every route into another app loses data (investments
  especially).

It still works for him today; the work is to be ready before macOS 28.

## 2. Options

| Option | Cost | Keeps history | Relearning | Lasts past macOS 28 |
|---|---|---|---|---|
| A. Keep Quicken 2017, import QFX files by hand | $0 | All | None | No |
| ~~B. Quicken Classic for Mac~~ (no subscription) | ~$50–100/yr | All (native) | Small | Yes, while subscribed |
| C. Moneydance (one-time ~$65) plus **our converter** | ~$65 once | Most, if the converter is good | Moderate | Yes |
| D. GnuCash plus our converter | $0 | Most | Large (accounting UI) | Yes |
| E. **Build our own Quicken-style app** | Our time | All (we control it) | Smallest, if we copy the layout | Yes |

Every option except A and B needs the same first piece: a **reader for the 2017 `.quicken2017`
file**. No such reader exists in Rust, and no tool converts the Mac SQLite file directly. It is
also a safety net, because it frees his data from Quicken whatever else we decide. So it is built
first, and the build-or-buy decision waits until it works on his real file.

## 3. Recommendation

1. **Now:** if Quicken 2017 still launches, the user keeps using it (option A) and imports QFX
   files downloaded from his bank. Nothing changes for him while we work.
2. **Phase 1:** build `qmac-reader`, a Rust library and CLI that reads a copy of his file losslessly into our
   own SQLite store and exports QIF and CSV. That makes options C and D real and is the
   foundation of E.
3. **Decision gate** (after Phase 1, with real numbers): choose C or E. His use is narrow
   (bills, reports, credit card reconciliation), so the test is specific. Do Moneydance's
   reminders, reports and reconcile feel close enough to Quicken for him, and does the converted
   data keep his scheduled bills, reconcile history and splits? If yes, **C** is far less work.
   If not, **E**, scoped to those three areas. The deadline is macOS 28, so there is time to
   do E properly.

## 4. Phase 0: facts from the user's Mac (no code)

- [x] Why: preparing for the macOS 28 Rosetta removal; it still works today
- [x] Mac model: 13-inch MacBook Pro 2020, Intel Core i5, macOS Tahoe 26.7.3 (2026-12-14). Intel, so
      Quicken 2017 runs without Rosetta and the macOS 28 removal doesn't touch it on this Mac; it does on
      his next one, which will be Apple Silicon (macOS 26 is the last for Intel).
- [ ] Copy of his `.quicken2017` bundle, made with Quicken closed, or simply his newest
      `.quicken2017backup` from the Automatic Backup folder (05 §1). If the file has a password,
      remove it first (File > Set File Password… > Remove Password): 2017 encrypts passworded
      files. The original is never touched.
- [ ] Also an export from Quicken 2017 in QMTF and CSV, as a cross-check
- [ ] Screenshots: sidebar plus register, a split, the reconcile window, the reports he uses,
      Bills. Most important: which register columns he has switched on (Clr? one Amount column, or
      Payment/Deposit?), because Quicken's defaults differ from our prototype (05 §3).
- [x] Paper checks: no. Banks: mostly BofA. Investments: probably not in Quicken.
      Subscription: no.
- [ ] How BofA transactions get in today (typed, or QFX/CSV downloaded and imported)
- [ ] Which reports he uses, and whether any are for taxes; whether he uses budgets
- [ ] Which credit cards he reconciles, and how often

## 5. Phase 1: `qmac-reader`

Read-only, introspective, lossless (02 §5).

- **Input:** a *copy* of `data` from the `.quicken2017` bundle. The schema is ModelBundle 22,
  listed in `docs/research/quicken-2017-model.md`. Check it is an unencrypted Core Data store
  (`ZACCOUNT` exists in `sqlite_master`). Open it with `?mode=ro&immutable=1`.
- **Raw staging layer:** load every table and column generically and keep `Z_PK`, `ZGUID`,
  `ZQUICKENID`, and the entity name from `Z_PRIMARYKEY`. Unknown columns go to an `extras` JSON
  field. Entity numbers and join-table names are resolved at runtime, never hard-coded.
- **Mapping layer:** staging rows become the domain model (§7). Dates are seconds since
  2001-01-01. Amounts are read as text and become `rust_decimal`, never `f64`.
- **Validation report:**
  - splits sum to the transaction amount
  - transfer legs pair up
  - the account balance matches Quicken's register balance on a date the user reads off his screen
  - the last reconcile's ending balance holds (`ZACCOUNT.ZRECONCILEINFO`; 2017 keeps no
    older reconcile history)
  - share counts per security
- **Exports:** our SQLite store; QIF for Moneydance and GnuCash; CSV per account.
- **Tests:** synthetic Core Data fixtures built from the `quicken-mac-mcp` schema DDL, plus his
  real file, kept outside the repo in `/samples/` (gitignored).
- **First task on his file:** run the probe checklist in 02 §7. The 2017 table and column names
  are now known from the app's own model (05 §2); the probe checks the values: status codes,
  `ZRECONCILEINFO` and `ZRECURRENCEEND` blobs, `ZSCHEDULEENTRY.ZPATTERN` RRULE strings, and how
  closed and hidden accounts are stored.

## 6. Phase 2+ (only if E is chosen): the app

### Stack (04)
- **Rust core:**
  - `rusqlite` with one SQLite file as the document
  - `rust_decimal` for money, `jiff` for dates
  - our own OFX/QFX, QIF and CSV importers. The Rust OFX crates are immature, so OFX parsing is
    built on `quick-xml` plus an SGML pre-pass.
- **UI:** Tauri 2, with the register as a plain HTML table windowed by month (VoiceOver handles
  that better than virtualised ARIA grids). The core stays independent of the UI, so a SwiftUI
  shell over UniFFI remains possible if accessibility forces it.
- **Python:** development tooling: fixture generation, and `ofxtools` as an oracle for checking
  our OFX parser. The project is GPL-3, so GPL dependencies are allowed.
- **Shipping:**
  - A universal `.app` (`tauri build --target universal-apple-darwin`), ad-hoc signed rather
    than Developer ID signed, built by GitHub Actions (or the developer's Mac laptop) and
    installed by hand from the run's `OpenQuickLedger-mac` artifact. He clears
    "Open Anyway" (System Settings > Privacy & Security) once per install.
  - Every build passes `python3 tools/check_mac_app.py <app>` (arm64 and x86_64 in every
    binary, arm64 signed, nothing newer than macOS 26), then a launch on an Apple Silicon and an Intel Mac (both in CI); on his Mac, Activity Monitor's
    Kind shows "Apple". See `docs/adr/0001-native-universal-mac-build.md`.
  - No auto-updater at first; updates are rare and installed in person or over a remote
    session.
- **Backups:** `VACUUM INTO` snapshots on quit and daily, kept next to the file and covered by
  Time Machine.

### Workspace layout (sketch)
```
crates/
  core/            domain types, money, store (SQLite schema + migrations)
  qmac-reader/     Phase 1 importer for .quicken2017 (staging + mapping + validate)
  import/          QFX/OFX, QIF, CSV; dedupe by FITID, then by date+amount
  reports/         queries producing report tables; PDF via typst or webview print
  app/             Tauri shell + HTML/JS front end
tools/             Python dev scripts (fixtures, oracles)
```

### Screen layout, copied from Quicken 2017 (03 §1)
- **Sidebar:**
  - All Transactions; Banking (Checking, Savings, Credit Card); Investing (Brokerage,
    Retirement); Property & Debt
  - a balance per account and group, and net worth at the bottom
  - closed accounts read-only, hidden accounts filtered out
- **Main sections:** Dashboard (later), Reports, Budget (later), Bills.
- **Register:**
  - **Columns:** Quicken 2017's checking default is Status, Date, Check #, Payee, Category,
    Attachments, Amount (one signed column), Balance; Clr, Payment/Deposit (Charge/Payment on
    cards), Memo/Notes, Tags and Transfer are optional. Match whatever his screenshots show
    (05 §3).
  - **Bars:** a filter bar on top (date range, status, search) and a toolbar along the bottom
    (New, Edit, Split, Delete, Schedule, Paid, Print, Reconcile, Columns, Settings).
  - **Editing:** a blank new row, inline editing, and payee autofill from his previous
    transaction with that payee.
- **Keys** (05 §4, from the 2017 menus and help):
  - dates: `t` today, `+`/`-` a day, `.`/`,` a week, `w`/`k` week start/end, `m`/`h` month
    start/end, `y`/`r` year start/end
  - Cmd-N new transaction, Opt-Cmd-N new scheduled, Cmd-E edit, Cmd-D duplicate, Cmd-R mark as
    paid, Shift-Cmd-N add split, Opt-Cmd-S show splits, Delete deletes. Reconcile has no
    shortcut in 2017; our Cmd-L is an extra.
- **Downloads:** imported transactions go straight into the register, marked by a dot (new) or
  a pencil (matched), with Last Downloaded and Not Reviewed filters. There is no separate accept
  step, as in Quicken Mac.
- **Look:** large type by default, high contrast, generous click targets, no jargon.

### MVP feature cut (03 §4, narrowed to his use)
- **Must:**
  - the sidebar and register above
  - splits; transfers through Category
  - reconcile: statement date and balance, tick off cleared transactions, difference to 0,
    Finish
  - import QFX, OFX and CSV with matching
  - bill and income reminders (Enter/Skip)
  - the category editor with merge; a payee list
  - five reports (spending by category, spending by payee, income vs expense, net worth over
    time, transaction list), with print, PDF and CSV. Adjust to the reports he actually uses.
  - backup and restore
- **Emphasis**, as his main use:
  - Bills (upcoming list, Mark as Paid/Skip, amounts that vary)
  - reports
  - credit card reconcile
- **Should:** tags, attachments, a simple yearly budget, loans with a manual balance.
- **Not doing:**
  - check printing, bill pay, mobile app
  - investment accounts, unless his file turns out to have them
  - lot-level tax reports, forecasting, multi-currency, business features. Quicken Mac lacked
    most of these anyway. Automatic bank sync (SimpleFIN, about
  $15/yr) is an optional later add-on. Direct Connect is ruled out, because BofA dropped it.
- **BofA import:** make QFX/CSV downloads from BofA's website painless: drag a file onto the
  window, skip duplicates, then a "new" filter. Tested with real BofA files.

## 7. Domain model (draft; terms go to `GLOSSARY.md` once settled)

- **Accounts and the payee/category lists:** Account (with type and group), Category
  (hierarchical), Tag, Payee.
- **Transactions:**
  - Transaction (status: uncleared/cleared/reconciled), SplitLine, which holds the category, tags
    and any transfer link
  - TransferLink, ReconcileSession (from 2017 only the last or in-progress one exists)
  - ScheduledTransaction (an iCalendar RRULE from `ZSCHEDULEENTRY.ZPATTERN`, plus an end date or
    count)
- **Budgets and rules:** Budget, QuickFill and renaming rules.
- **Investments:** Security, SecurityPrice, InvestmentAction (enum), Lot (derived, recomputed),
  Attachment.
- **Every imported entity keeps:**
  - its original Quicken IDs
  - created/modified timestamps
  - an `extras` JSON field, so nothing is dropped.

Full list: 02 §6.

## 8. Risks

- **The 2017 column values are unverified until we see his file.** The table and column names are
  known (ModelBundle 22, 05 §2), but status codes and archived blobs are not. The reader still
  reads the schema at run time, because his file could carry an older model if it was never
  migrated.
- **The encrypted-at-rest stub:** if his file is encrypted while Quicken is closed, he needs a
  one-time password removal in Quicken.
- **Bank connectivity keeps eroding:** plan around file import, not live sync.
- **VoiceOver on large web tables may force a SwiftUI front end:** keep the core separate from
  the UI.
- **Repeating Quicken's Rosetta problem:** an Intel-only helper or library slipped into the
  bundle would bring Rosetta back. Mitigation: everything is universal, and the checker fails
  the build otherwise (ADR 0001).
- **A Mac is needed for building and QA:** the developer's laptop. Develop and test the core
  on Linux; check the UI on the laptop at each milestone.
- **Support is remote, for one non-technical user:** updates must be silent and safe, and
  backups automatic.

## 9. Task checklist

- [x] Project scaffold, agent-skills docs
- [x] Research: alternatives, data format, features/UI, connectivity/stack
- [x] Read the Quicken 2017 app bundle: data model, register defaults, keys, help book
      (`docs/research/05-quicken-2017-app.md`, `tools/qmac_model.py`)
- [ ] Phase 0 facts from the user's Mac (§4)
- [x] Mac target decided: universal, ad-hoc signed, macOS 26 Tahoe+ (ADR 0001, amended); build checker
      `tools/check_mac_app.py` with tests (`python3 -m unittest discover -s tools`)
- [ ] First Tauri build passes the checker and runs natively on his Mac (Intel; CI also launches it on Apple Silicon)
- [ ] Run the 02 §7 probe on his copy; write `docs/research/05-real-schema.md`
- [x] Phase 1 `qmac-reader`: staging, mapping, validation (`crates/qmac-reader`). Not built: QIF/CSV export,
      which only option C needed. Proving it on his file waits on the copy above.
- [x] Decision gate: E, in practice. After the first Mac build (PR #2) the user asked for the whole
      application; ADR 0002 records the stack. The Moneydance/GnuCash trial (option C) was not run.
- [x] MVP spec and tickets: `.scratch/interface-design/spec.md` and tickets 01–12; build order in
      `.scratch/full-app/PLAN.md` (steps 1–5 done, the Mac hand checks open)
- [x] Local database encryption at rest: `.scratch/data-store/issues/01-encrypt-local-db.md`
