# Review follow-ups (2026-12-17)

Goal: the items deferred or flagged after the architecture pass, in the developer's order. Branch `followups`
from `local`; fast-forward `local` when done.

## Verify

- `cargo test --workspace`, `cargo clippy -q --workspace --all-targets` (and src-tauri `--features e2e`),
  `cargo fmt --all --check`.
- `tools/trace.sh` against a baseline from `local` at the start (bd905f6..d97cb37); every difference explained.
- `tools/walkthroughs.sh`; release e2e (`node src-tauri/e2e/app-e2e.js`).

## Order

1. [x] Context menus from `MenuId`: one catalogue for ids and labels, menu bar and right-click alike.
2. [x] Quicken merge and the book's transfer rule. Not routed through `put_txn`: that rebuilds a transfer's other
   side from this one (a new leg starts uncleared), while Quicken brings both sides with their own cleared state,
   and a per-transaction `put_txn` is quadratic on a large file. Instead the book owns the rule as a check,
   `Book::bad_links`, asserted after `put_txn`, after a Quicken merge, and at every step of the random walks.
   Two deliberate breaks of the merge each trip it.
3. [x] Sample data: rename the real bank to an invented one in tracked files (no history rewrite).
4. [x] Tests out of every source file, then split `quicken.rs`. See "Tests out" below.
5. [x] Ticket for the 7-day fuzzy match in the Quicken merge (needs-triage): `issues/01-quicken-near-date-match.md`.
6. [x] Then, any order: `Scope` enum in `list.rs`; exhaustive intent dispatch; `GLOSSARY.md`.

## Tests out

Target: no source file holds tests. `src/foo.rs` ends with `#[cfg(test)] mod tests;` and its tests live in
`src/foo/tests.rs` (a child module, so they keep reaching private functions; `crates/*/tests/` would not).

- [x] 4a. A script moves each `mod tests { … }` block out: 17 files in core, `devserver/src/main.rs`,
  `qmac-reader` `map.rs` and `rrule.rs`, `store` `wrap.rs`. It drops one indent level and fixes the
  `include_str!` paths, which sit one folder deeper.
- [x] 4b. Proof: `cargo test --workspace -- --list` names the same tests before and after; trace identical;
  clippy and fmt clean. One commit, the move only.
- [x] 4c. Split `quicken.rs` by what it does: reading a file and the shared wording (`quicken.rs`), making a
  book from a file (`quicken/build.rs`), merging into a book in use (`quicken/merge.rs`). The tests stay in one
  `quicken/tests.rs`: they drive the module through `read_into`, `to_book`, `add_to_book` and `chosen` and
  share their fixtures, so splitting them by inner file would tie them to where a function lives.

Stays as it is: `monkey.rs` and `testkit.rs` are already test-only files; `qmac-reader/tests` and
`store/tests` are already separate; `security::KEY_SEED` is the hook that makes recovery keys repeatable in
tests, so it stays beside `new_key`.
