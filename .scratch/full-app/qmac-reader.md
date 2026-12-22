# Quicken 2017 reader (PLAN step 3)

Read the user's Quicken 2017 file into a book, without ever writing to it. Built against a synthetic
ModelBundle 22 store until the developer has a copy of his file; every value whose meaning is unverified is
reported, not guessed silently.

## Shape

- `crates/qmac-reader` (`qmac_reader`), no dependency on `oql_core`:
  - **staging**: copies `data` (or `catalog`) and any `data-wal` into a private temp folder and opens only that
    copy, so changes Quicken hasn't checkpointed are seen and the user's file is never opened by SQLite. Refuses
    anything without `ZACCOUNT` (an encrypted file or not Quicken), reads `Z_PRIMARYKEY` for entity numbers, and
    loads every row of every table as column -> value. Nothing is hard-coded to an entity number.
  - **mapping**: staging rows -> a neutral `Quicken` model (accounts, transactions with split lines, transfers
    paired, categories as `Parent: Child`, payees, schedules with their RRULE). Amounts are read as text and become
    exact cents; dates are seconds since 2001-01-01, stored at 12:00 UTC (seen in a real file). Tombstones
    (`ZDELETIONCOUNT > 0`) and rows without an account are skipped and counted. A transfer whose other side was
    deleted is reported unpaired; a transaction with no date is reported, not dated 2001-01-01.
  - **validation**: splits sum to the amount, transfer legs pair, per-account balances, the last reconcile's
    ending balance, plus the unverified values seen (status codes, account types, time of day of dates, RRULEs
    not understood), so the first run on his file says what to check.
  - `qmac-read <bundle or data file> [--book out.json] [--staging out.json]`: prints the report.
- `oql_core` maps `Quicken` -> `Book` and runs the import; the shells pick the file and pass its path.

## Assumptions to check on his file (02 §7)

- `ZRECONCILESTATUS`: 0 not cleared, 1 cleared, 2 reconciled (ponytail; reported as seen)
- `ZACTIVE = 0` is a closed account; hidden accounts unknown (`ZFILTERS`)
- Amounts are dollars, signed from the account's side; a date is that day's 12:00 UTC (seen), and local midnight
  anywhere from UTC-12 to UTC+11 reads as the same day
- `ZTRANSFER` holds the counterpart entry's `ZQUICKENID`; else `ZTARGETACCOUNT`/`ZSENDACCOUNT`
- The opening balance is the transaction in `ZACCOUNT.ZOPENINGBALANCEPLACEHOLDER`

## Tasks

- [x] Crate, staging layer, synthetic fixture builder (ModelBundle 22 tables, shuffled entity numbers)
- [x] Mapping: accounts, types, opening balance, transactions, splits, categories, payees, transfers, status
- [x] Schedules: RRULE -> repeat (weekly, biweekly, monthly, quarterly, semiannual, yearly), next date
- [x] Validation report and `qmac-read`
- [x] Into the app: setup's "Bring in my Quicken 2017 file" picks the
      bundle, read it, show what came in, and start the book from it; walkthrough on the dev server
- [x] e2e: the built app imports the fixture (28/28)
