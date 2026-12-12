# 04: Bills & Income

**What to build:** The upcoming list (late, due soon, later), Enter (with amount change), Skip, and the new/edit reminder form (payee, amount, account, category, repeat rule).

**Blocked by:** 02

**Status:** done

- [x] User stories 12–15 walkable (`ui/checks/bills-walkthrough.js`, 25 checks)
- [x] Late and due-soon states readable without colour alone ("4 days late" with an alert icon; "Due in 2 days" with a clock icon)
- [x] Entered bills get a PAID / RECEIVED stamp; the landing animation is off under reduced motion
- [x] Transfer reminders (card payments) create both sides; split reminders enter as splits
- [x] Schedule… in the register prefills a new reminder from the selected transaction
- [x] Both looks at 1280x800 and 1920x1080 (`.impeccable/review/04/`); detector clean on `index.html#bills`

## Follow-ups

- The stamp lands in "Entered this month", which is often below the fold. The status message confirms the entry, so the list does not scroll.
- Repeat rules cover the common cases (weekly, every 2 weeks, monthly, quarterly, every 6 months, yearly, once). Quicken's "last business day" and "twice a month on the 1st and 15th" are not covered yet; check the user's reminders in ticket 10.
- No reminder for an amount that changes each time (estimate only). Utilities use "Use this amount for future bills too".
