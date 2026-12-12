# 03: Register

**What to build:** The account register: filter bar on top, month table, blank new-transaction row with payee autofill, inline edit, split window, transfers via category, cleared ticks, toolbar at the bottom, Quicken date keys and shortcuts. Bank and credit card variants (Payment/Deposit vs Charge/Payment).

**Blocked by:** 02

**Status:** done (prototype in `ui/`; follow-ups below)

- [x] User stories 4–10 and 25 walkable in the prototype
- [x] Split window balances to the transaction total before it can close
- [x] Screenshots at both sizes; keyboard-only entry of a transaction works
- [x] Detector clean on the served page

Evidence: `node ui/checks/register-walkthrough.js` (26 checks pass: Ctrl-N, t/− date keys, payee autofill, Return saves, Ctrl-Z, validation messages, transfer mirrored into the other account, split balance gate and "Make the amount", filters and search with empty state, arrow keys, Delete with Undo, Return to edit, closed and hidden accounts, no console errors). Screenshots in `.impeccable/review/03/`.

## Follow-ups

- All Transactions (combined register with an Account column) is still a placeholder.
- A transfer inside a split line (mortgage principal to Mortgage) is not mirrored into the other account yet.
- Memo/Notes column and the details inspector (Quicken's Shift-Cmd-I) are not built.
- Sorting by clicking a column header is not built.
- Rows use roving focus with arrow keys; check with VoiceOver on the Mac (ticket 10).
