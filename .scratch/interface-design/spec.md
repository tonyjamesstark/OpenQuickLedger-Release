# Spec: interface design

Status: ready-for-agent

## Problem Statement

The user has run his money in Quicken 2017 for Mac for years. When macOS 28 drops Rosetta (expected
autumn 2027), Quicken 2017 stops launching. Whatever replaces it must feel like the same program:
the same places, the same words, the same monthly routine (bills, reports, credit card
reconcile), on a laptop screen or a large monitor, with a mouse, and with older eyes.

## Solution

Design the app's screens as clickable static HTML prototypes in Quicken 2017's layout, in one new
visual style chosen with the developer, at large type and high contrast. The prototypes become
the Tauri front end later, so they are built from real components and tokens, not pictures.
Product truth is in `PRODUCT.md`; layout research is in `docs/research/03-features-and-ui.md`.

## User Stories

1. As the user, I want my accounts listed down the left, grouped as Banking, Credit Cards and Property & Debt, with a balance on each, so that I can see where I stand at a glance.
2. As the user, I want net worth at the bottom of the account list, so that I see the total without running a report.
3. As the user, I want to click an account and see its register, so that I get to my transactions the way I always have.
4. As the user, I want the register columns I know (cleared, date, check number, payee, category, payment, deposit, balance), so that nothing looks unfamiliar.
5. As the user, I want a blank row at the bottom of the register to type a new transaction into, so that entering one is quick.
6. As the user, I want the payee to fill in from my last transaction with that payee, including category and amount, so that I type less.
7. As the user, I want to split one payment across several categories, so that my mortgage payment can show principal, interest and escrow.
8. As the user, I want to move money between my accounts by choosing the other account as the category, so that a card payment shows in both registers.
9. As the user, I want to filter the register by date range, status and a search box, so that I can find a transaction.
10. As the user, I want Quicken 2017's keyboard shortcuts (the date keys t, +, -, ., ,, w, k, m, h, y, r; Cmd-N, Cmd-E, Opt-Cmd-S, Opt-Cmd-N, Cmd-R), so that my habits still work. (Cmd-L to reconcile is our addition; 2017 has no reconcile shortcut. See `docs/research/05-quicken-2017-app.md` §4.)
11. As the user, I want large text and big click targets on both my laptop and my big monitor, so that I can read and click without straining.
12. As the user, I want a Bills list of what is due soon, with late ones flagged, so that I don't miss a payment.
13. As the user, I want to enter a bill when I pay it, changing the amount if it differs, so that the register stays right.
14. As the user, I want to skip a bill this month, so that a one-off change doesn't break the schedule.
15. As the user, I want to set up a new repeating bill or income, so that Social Security, pension and utility bills appear on their own.
16. As the user, I want to reconcile a credit card against its statement (statement date and balance, tick off charges, difference to zero, finish), so that I know my records match the bank's.
17. As the user, I want reconcile to show plainly what is left to tick and by how much I'm off, so that I can find a mistake.
18. As the user, I want to finish later if I'm interrupted, so that I don't lose my ticks.
19. As the user, I want the reports I rely on (spending by category, spending by payee, income vs expense, net worth over time, a transaction list), so that I can answer questions and do taxes.
20. As the user, I want to choose a report's date range and accounts, so that it covers what I need.
21. As the user, I want to print or save a report as PDF, so that I can file it or give it to the accountant.
22. As the user, I want to drag a file downloaded from Bank of America onto the window, so that new transactions come in.
23. As the user, I want imported transactions marked as new, and matched to ones I typed in myself, so that nothing is duplicated.
24. As the user, I want plain-word messages when something goes wrong, so that I know what to do or who to ask for help.
25. As the user, I want an undo for edits and deletes, so that a slip is never permanent.
26. As the developer, I want one token set and component vocabulary across all screens, so that later screens stay consistent.
27. As the developer, I want each prototype screen to work with the keyboard and with VoiceOver, so that accessibility isn't bolted on later.

## Implementation Decisions

- Visual world chosen in ticket 01 from four mockups (`.impeccable/mocks/decision/`); the choice and its direction contract go in the register surface brief under `.impeccable/surfaces/`.
- Layout is fixed by Quicken 2017 (`PRODUCT.md` brand commitments); the style supplies only palette, type, density and one signature touch.
- Prototypes are plain HTML/CSS with a little vanilla JS, sample data clearly labelled, in `ui/`. No framework or build step until one earns its place.
- Shared tokens and components live in one stylesheet; each screen is its own page.
- Register renders a month at a time as a real `<table>` (better VoiceOver behaviour than a virtualised grid).
- Base type at least 17 px; click targets at least 32 px tall; contrast at least WCAG AA, aiming for AAA on body text.
- Verify on WebKit (the engine Tauri uses on macOS) at 1280x800 (13" laptop) and 1920x1080 (large monitor).
- `DESIGN.md` is written from the finished screens at the end (ticket 09), not before.

## Testing Decisions

- Each screen: screenshots in WebKit at both sizes, keyboard walk-through of its main task, impeccable detector run, finish review.
- Behaviour tests come later with the real app; prototypes are judged by looking and by walking the task.
- Final check: the user's own screenshots (ticket 10) against the prototypes, and if possible the user trying the prototype.

## Out of Scope

Check printing, bill pay, investments, budgets, mobile, onboarding/first-run wizard, the Rust core, real data.

## Further Notes

Many layout details in 03 are from current Quicken Classic help pages or memory. `docs/research/05-quicken-2017-app.md` is read from the 2017 app itself and overrides 03. The user's screenshots override both, because he can customise columns.
