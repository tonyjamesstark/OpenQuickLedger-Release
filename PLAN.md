# Plan: life after Quicken 2017 for Mac

Goal: the user keeps the Quicken 2017 workflow and all of his history, at minimal cost and with minimal
relearning, on a Mac that will keep getting macOS updates.

Research, with sources and confidence tags: `docs/research/01-alternatives.md`,
`02-data-format.md`, `03-features-and-ui.md`, `04-connectivity-and-stack.md`.

## Decided (2026-12-10)

- **Why now:** this is preparation for macOS 28 dropping Rosetta (expected autumn 2027).
  Quicken 2017 still serves him until then.
- **No subscription**, so option B (Quicken Classic) is out.
- **His use:** mostly Bills & Income, reports, and credit card reconciliation.
- **Not needed:** check printing.
- **Banks:** mostly Bank of America. BofA dropped Direct Connect in 2025-12, so data arrives as
  QFX/CSV files downloaded from its website.
- **Investments:** brokerage accounts exist elsewhere, probably not tracked in Quicken. The reader
  still preserves any investment data it finds; the app does not build investment features
  until a need shows.
- **No Apple signing or notarization.** He clears Gatekeeper's "Open Anyway" once per
  install, with help.
- **GPL is fine:** the project can be GPL-3, so GPL libraries such as `ofxtools` may ship.
- **Builds** happen on the developer's Mac laptop when needed; no macOS CI.

## 1. What actually broke

- Quicken 2017's online services (downloads, bill pay, updates) ended **2020-04-30**. The app
  itself keeps running offline and nothing locks the data file. (01, excerpt-level source)
- It is a 64-bit Intel app. On Apple Silicon it runs under Rosetta 2. There are reports of it
  working on Sonoma and Sequoia, but none yet for macOS 26 Tahoe.
- Apple keeps full Rosetta through macOS 27. With **macOS 28 (expected autumn 2027)** only a
  gaming subset remains, so Quicken 2017 stops launching then. That is the hard deadline.
- The only product that opens the 2017 file directly is **Quicken Classic for Mac**
  (subscription, about $50–100 a year). Nothing else reads `.quicken`. Quicken 2017 exports only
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

Every option except A and B needs the same first piece: a **reader for the 2017 `.quicken`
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
- [ ] Mac model, Intel or Apple Silicon, macOS version
- [ ] Copy of his `.quicken` bundle, made with Quicken closed. If it has a password or
      "encrypt when closed", remove it in Quicken first. The original is never touched.
- [ ] Also an export from Quicken 2017 in QMTF and CSV, as a cross-check
- [ ] Screenshots: sidebar plus register, a split, the reconcile window, the reports he uses,
      Bills & Income
- [x] Paper checks: no. Banks: mostly BofA. Investments: probably not in Quicken.
      Subscription: no.
- [ ] How BofA transactions get in today (typed, or QFX/CSV downloaded and imported)
- [ ] Which reports he uses, and whether any are for taxes; whether he uses budgets
- [ ] Which credit cards he reconciles, and how often

## 5. Phase 1: `qmac-reader`

Read-only, introspective, lossless (02 §5).

- **Input:** a *copy* of `data` from the bundle. Check it is an unencrypted Core Data store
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
  - reconcile ending balances hold
  - share counts per security
- **Exports:** our SQLite store; QIF for Moneydance and GnuCash; CSV per account.
- **Tests:** synthetic Core Data fixtures built from the `quicken-mac-mcp` schema DDL, plus his
  real file, kept outside the repo in `/samples/` (gitignored).
- **First task on his file:** run the probe checklist in 02 §7, because the 2017 schema has not
  yet been verified (the references were captured from Quicken 9.x).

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
  - Unsigned `.app` built on the developer's Mac laptop and installed by hand. He clears
    "Open Anyway" once per install.
  - No auto-updater at first; updates are rare and installed in person or over a remote
    session.
- **Backups:** `VACUUM INTO` snapshots on quit and daily, kept next to the file and covered by
  Time Machine.

### Workspace layout (sketch)
```
crates/
  core/            domain types, money, store (SQLite schema + migrations)
  qmac-reader/     Phase 1 importer for .quicken (staging + mapping + validate)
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
- **Main sections:** Dashboard (later), Reports, Budget (later), Bills & Income.
- **Register:**
  - **Columns:** Status (blank/c/R), Date, Check #, Payee, Category, Memo, Payment, Deposit,
    Balance. Tags is optional.
  - **Bars:** a filter bar on top (date range, status, search) and a toolbar along the bottom
    (New, Edit, Split, Delete, Schedule, Reconcile).
  - **Editing:** a blank new row, inline editing, and payee autofill from his previous
    transaction with that payee.
- **Keys** (03 §1, from Quicken's shortcut list):
  - dates: `t` for today, `+`/`-` for a day forward or back, plus the week/month/year keys
  - Cmd-N new transaction, Cmd-L reconcile, Opt-Cmd-S split, Cmd-J write check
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
  - Bills & Income (upcoming list, Enter/Skip, amounts that vary)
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
  - TransferLink, ReconcileSession
  - ScheduledTransaction (a recurrence rule from Quicken's `ZRECURRENCEJSON`)
- **Budgets and rules:** Budget, QuickFill and renaming rules.
- **Investments:** Security, SecurityPrice, InvestmentAction (enum), Lot (derived, recomputed),
  Attachment.
- **Every imported entity keeps:**
  - its original Quicken IDs
  - created/modified timestamps
  - an `extras` JSON field, so nothing is dropped.

Full list: 02 §6.

## 8. Risks

- **The 2017 schema is unverified until we see his file.** The schema references came from Quicken 9.x;
  the reader must not assume columns exist.
- **The encrypted-at-rest stub:** if his file is encrypted while Quicken is closed, he needs a
  one-time password removal in Quicken.
- **Bank connectivity keeps eroding:** plan around file import, not live sync.
- **VoiceOver on large web tables may force a SwiftUI front end:** keep the core separate from
  the UI.
- **A Mac is needed for building and QA:** the developer's laptop. Develop and test the core
  on Linux; check the UI on the laptop at each milestone.
- **Support is remote, for one non-technical user:** updates must be silent and safe, and
  backups automatic.

## 9. Task checklist

- [x] Project scaffold, agent-skills docs
- [x] Research: alternatives, data format, features/UI, connectivity/stack
- [ ] Phase 0 facts from the user's Mac (§4)
- [ ] Run the 02 §7 probe on his copy; write `docs/research/05-real-schema.md`
- [ ] Phase 1 `qmac-reader`: staging, mapping, validation, QIF/CSV export
- [ ] Trial import of the QIF into Moneydance (trial version) and GnuCash; record what is lost
- [ ] Decision gate: C or E (write an ADR in `docs/adr/`)
- [ ] If E: `/to-spec` the MVP, then `/to-tickets`
- [ ] Interface design in parallel: `.scratch/interface-design/` (spec and tickets 01–10)
