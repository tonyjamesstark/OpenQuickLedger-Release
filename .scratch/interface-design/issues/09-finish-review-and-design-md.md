# 09: Finish review and DESIGN.md

**What to build:** Impeccable detector run, the finish review over all screens, fixes, then DESIGN.md and `.impeccable/design.json` written from the built screens.

**Blocked by:** 08

**Status:** done

- [x] Finish reviewer verdict recorded
- [x] DESIGN.md and design.json exist and match the built tokens

## Detector

`ui/checks/capture-all.js` captures 12 screens (checking and card registers, All Transactions, Bills & Income, the reports list, two reports, reconcile in progress, the import summary, Settings, unlock, recovery key setup) in both looks at 1280x800 and 1920x1080 into `.impeccable/review/09/`. It also saves static snapshots for the detector.

All 24 snapshots are clean. The only hits are text-occlusion on the import summary, from the page sitting behind the open dialog (a known false positive). This pass fixed two real findings: the Checkbook PAID stamp at 4.49:1 contrast (stamp opacity .9 → .95, now 4.8:1), and wrapped bill detail lines at 1.25 line height (now 1.35).

## Finish review

**Verdict: ship after fixes.** Both looks match their comps in layout, type, material and ground. Fixed:

1. **Signature stamp:** RECONCILED was promised in the direction contract but never built. It now lands next to the account name when a reconcile finishes, stays while the confirmation does, and Undo removes it (3 new checks in the reconcile walkthrough).
2. **Type under 17px:** every size below 15px went up: 13 → 15, 14 → 16, 12 → 14, 11 → 12 for the CLOSED pill. Column headers, sidebar group heads, the Look toggle, bill details, chart axes and hints are now 15–16px. Subtitles and the message line are 16px.
3. **Sidebar truncating names:** the sidebar is now 300–340px wide (was 260–320). Account and group names wrap instead of ending in "…".
4. **Targets under 32px:** cleared ticks and reconcile ticks are now 32px (were 28px), and the Look toggle is 34px tall.
5. **Eyebrow on the password screens:** removed. The unlock screen's heading is now the app name, with "Type your password" as the field's visible label. The other gate screens have no app name.
6. **Setup warning:** "Keep it with your important papers…" is now 17px in full ink (was 15px grey).
7. **Payee far from category at 1920:** register columns have a wide-screen set (≥1600px) that shares the spare width with the amounts and category. The gap from payee to category drops from about 670px to about 490px. WebKit ignores `max()` in `<col>` widths, so the sizes are classes plus a media query.

Two review points not taken:
- **Register opening on "This month" (review #7):** Quicken opens a register on All Dates. The spec's "a month at a time" meant how the table renders, not the default filter. The partly hidden top row under the sticky header is normal for a scrolled table.
- **Scrolling the Bills list to a new PAID stamp:** ticket 04 decided against it. The status message confirms the entry.

Knock-on fixes the new sizes needed: the card register's search box wrapped to its own line (it now shrinks to 200px before wrapping). The reconcile summary pushed "Statement balance" to a second row (gaps narrowed). Bill detail lines were cut off (they now wrap, with row padding). The reconcile tick column was clipping the larger tick (56 → 64px). The Checkbook "CLR" header was clipped (column 60px).

## Contrast pass (found while writing DESIGN.md)

- **Focus ring:** the amber was 2.26:1 on the manila band. It is now #a1650f on light surfaces (4.8:1 on white, 3.5:1 on manila), and #e0a040 on the steel sidebar through a new `--focus-on-shell` token (5.2:1). One colour could not pass on both the steel and the manila.
- **Control outlines:** buttons, selects, the search box, text fields and the cleared/reconcile ticks were 1.7–1.9:1 at rest. They are now `--control-line` at 3.7:1 in both looks.
- **Sentence text:** the last 15px text went to 16px: errors, report descriptions and dates, small buttons, the back link, "Show hidden accounts" and category child rows. Checkbook group heads are 15px.

## DESIGN.md

`DESIGN.md` and `.impeccable/design.json` were written from the built CSS and these screenshots. Every hex in them was checked by script against `ui/styles.css`. They record both looks' tokens, type, row rhythm, components, the message/undo/error patterns, the accessibility floors (including a 3:1 boundary rule), and what is deliberately absent.

Screenshots in `.impeccable/review/` are gitignored. Run `ui/checks/capture-all.js` to regenerate them.

## Follow-ups

- Ticket 10: check everything against the user's own Quicken screenshots once they are in `samples/`.
- Token tidy-up DESIGN.md lists as drift: Checkbook hard-codes `--bal-line` and the #f7fbf8 row stripe, several values could be aliases, a few rules are declared twice, the CLOSED tag is 12px caps, and chart gridline labels are 13px.
- At 1280, long payees in the card register ("Payment from Acme Checking") still end in "…". A tooltip or a wider payee column on small screens is worth weighing after the user has tried it.
