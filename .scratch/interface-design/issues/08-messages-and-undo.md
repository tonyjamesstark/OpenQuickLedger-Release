# 08: Messages, errors and undo

**What to build:** The app's shared patterns for confirmations, errors, empty states and undo, applied across tickets 03–07.

**Blocked by:** 03, 04, 05, 06, 07

**Status:** done

- [x] Every destructive action has undo instead of an "are you sure" dialog (`ui/checks/messages-walkthrough.js`, 27 checks; its source audit fails on any `confirm`/`alert` or unlabelled undo point)
- [x] Every error says what happened and what to do (the same audit collects all 32 error strings from the source and requires an instruction in each)

## The patterns

- **Confirmation** is a sentence in the toolbar's message line saying what changed, with the amount: "Deleted “AT&T”, 84.99." One shared renderer (`msgHTML`) on every screen. Leaving a screen clears it, so a message never describes something on another screen.
- **Undo** follows every change. Each undo point has a label, so the button reads "Undo deleting “AT&T”, 84.99" to VoiceOver and the result says "Undid deleting “AT&T”, 84.99." Ctrl/Cmd-Z works on every screen, 50 steps deep; "Nothing to undo." when empty. No Redo yet.
- **Errors** sit next to what caused them (under the edit row, in the dialog, beside the report dates), mark the field, move focus to it, and clear as soon as you type. Wording: what is wrong, then what to type or choose, with an example ("Type the payment as a number, for example 68.40.").
- **Decisions, not warnings:** the only dialog that stops you is one with real choices (reconcile "Not balanced yet": keep looking, finish later, add an adjustment). Import's summary is information with Undo.
- **Empty states** say why and what to do: an empty register points to New and Import file…; a report with nothing in its dates names the dates (and the account), says when the records start if the dates are earlier, and points to the date and account pickers.

## Changes made in this pass

- Reconciled transactions: clicking R now unmarks it (back to cleared), with Undo. Deleting one is allowed, with Undo, and the message says the reconciled balance changed. This replaces an error that pointed to an unmark feature that didn't exist, and settles ticket 05's "no unreconcile" follow-up.
- Report message line now has Undo like the others.
- Net worth: a flat line is centred with whole-number steps instead of cent-sized ones; "No change since…" instead of "Up 0.00"; dates no longer show the year twice.
- Wording: amounts ("Type the payment as a number…"), unknown transfer accounts ("Choose one from the list."), closed accounts ("Click Reopen account above…"), report dates ("Type an earlier From date or a later To date."), an import with nothing new ("download a later range of dates").

## Follow-ups

- Real app errors (file locked, disk full, a damaged file) follow the same pattern; write them with the Rust core, plus a "your data was not changed" line where true.
- Redo (Shift-Cmd-Z) and the Edit menu's "Undo <label>" come with the Tauri menu.
- The undo history lives in memory; it does not survive quitting. Saving is a separate decision with the storage design.
