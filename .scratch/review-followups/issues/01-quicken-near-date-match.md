# 01: Quicken merge joins payments up to a week apart

**Status:** done

**Where:** `crates/core/src/quicken/merge.rs`, `merge_txns`, the `near` match (marked `ponytail:`).

## What it does

When a Quicken file comes in again, each of its transactions is looked for in the book: first by
Quicken ID, then the same amount on the same day (same payee first). Failing those, a transaction
with the same payee and amount up to 7 days away counts as the same one, the closest first.

The near match only runs for transactions without a Quicken ID on one side. A book made by this
build keeps the IDs, so in practice it serves books made before IDs were kept, and transactions
whose date was changed in Quicken after such a book was made.

## The risk

Two real payments can be taken for one. A weekly $20 to the same payee, where one week is missing
from the book (deleted here, or not yet imported) and the file has it: the file's payment joins the
neighbouring week's instead, and the missing one never comes in. Nothing tells the user. The
`used` set stops two of the file's transactions joining the same one, but the choice is greedy, in
file order, so it can still pair them wrongly.

## Options

1. Keep it, but match one-to-one by closest date over all candidates, not greedily.
2. When more than one book transaction is near, don't guess: bring it in and say so, or ask.
3. Drop the near match. A date changed in Quicken then comes in as a second copy, which the user
   deletes; duplicates are visible, a wrongly joined payment is not.

## To decide

How many books from before Quicken IDs were kept exist, and whether a visible duplicate is better
than an invisible miss. Option 3 is the smallest change if old books don't matter.

## Decision (developer, 2026-12-17)

Old books don't matter: nothing has been made from real data yet. When an ID is missing on one side, warn of the
risk of mismatches, and err on making copies rather than losing a transaction.

Done: without an ID on one side, only the same date, payee and amount is the same transaction (the near-date match
and the same-day match on amount alone are gone). The import window then opens with what that means, and lists each
one that came in beside a transaction with the same amount within a week, as a possible copy.
