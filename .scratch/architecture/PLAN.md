# Architecture pass (2026-12-17)

Goal: the five deepening candidates from the improve-codebase-architecture review, all of them (developer,
2026-12-17). Structure changes; behaviour holds, except the two bugs candidate 1 fixes, each with its own test.

## Pin

- `cargo test --workspace`, all walkthroughs, the app e2e.
- Equivalence trace: the monkey walks write one line per step (intent, a hash of the reply, a hash of the book)
  when `OQL_TRACE=<dir>` is set. A baseline from 8cbb29e is diffed after each candidate; every difference is
  explained or fixed.

## Order

1. [x] Trace harness and baseline (`tools/trace.sh`).
2. [x] Bugs, test first: a bank row paying a transfer bill makes the other leg; Mark as Paid refuses a transfer
   into a closed account.
3. [x] Candidate 1: the book owns the money rules (add or change a transaction with its transfer legs and date
   order, pay a reminder, check a transfer category). Controllers parse, call, say.
4. [x] Candidate 3: one navigation module (show a screen, an account, a transaction) owning what is reset.
5. [x] Candidate 2: one transaction list module (`list.rs`) behind the register and All Transactions; no `pick()` mirroring.
6. [x] Candidate 4: one menu catalogue in core; the Tauri menu bar is built from it.
7. [x] Candidate 5: each dialog form owns its intents, submit and render behind one shape.
8. [x] Full verification, then the three reviews (mattpocock, pstack, ponytail).
9. [x] Review findings fixed (b6a8b71, 54f5243, d764862), each bug with a test that fails without its fix.

## Deliberate behaviour changes

- No screen move while a transaction is half typed (candidate 3). Bills' Go to and opening a report used to switch
  screens and leave an unsaved edit in another account. The UI can't reach it; the random walks did. Tested.
- All Transactions' selection no longer carries into the register (candidate 2). Tested.
- Re-importing Quicken no longer brings back a one-time bill finished here (`Book.ended_bills`), nor a lone leg of
  a transfer changed here (review fixes A, B).
- No path makes a transfer into a closed or missing account: split bills, split edits in Reconcile, Duplicate,
  and a download paying such a bill (review fix C, `Book::txn_problem`).

## Trace results (5,220 steps)

- Candidates 1, 4, 5: identical.
- Candidate 3: differs only by the no-move-while-editing change; identical with the old guards put back.
  New baseline `trace-c3`.
- Candidate 2: three walks differ, all from the selection change above.
- Review fixes, HEAD against dc017c7 (both with the FNV trace hash): identical. The walks don't reach the
  re-import or closed-transfer paths; the tests do.

