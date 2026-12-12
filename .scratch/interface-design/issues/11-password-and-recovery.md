# 11: App password, unlock and recovery key screens

**What to build:** The screens for data-store ticket 01: the unlock screen shown at launch when an app password is on; Settings > Password (turn on, change, turn off); the one-time recovery-key screen at setup (print or save, cannot be skipped); and "enter recovery key" when the Keychain entry or password is lost.

**Blocked by:** 02

**Status:** done

- [x] Unlock screen: one large password field, the app name, nothing else; Return unlocks
- [x] Wrong password: plain words, field keeps focus, no lockout or delay
- [x] Recovery key shown in large, grouped characters with Print and Save buttons; Continue enabled only after one of them
- [x] "Forgot password?" leads to entering the recovery key, then setting a new password
- [x] Both looks; 1280x800 and 1920x1080 screenshots; detector clean

Checked by `ui/checks/password-walkthrough.js` (48 checks). Prototype entry points: `index.html#locked` (password "maple street"), `#setup` (first run), `#nokey` (key missing on this Mac).

## What was built

- **Unlock:** the app name, "Type your password", one 54px field, Open, "Forgot password?". The accounts are hidden and app shortcuts do nothing until it opens. A wrong password says "That isn’t the password. Check that Caps Lock is off, then type it again.", selects the text for retyping and marks the field for VoiceOver. No lockout and no delay: the encryption key's own slowness (Argon2id) is the protection. Caps Lock on is pointed out as you type.
- **Recovery key:** 24 characters in six groups of four, set in two rows of three at 32px monospace. VoiceOver reads it one character at a time. Typing it forgives case, spaces, dashes and O/0, I/L/1 mix-ups (Crockford base32 has no O, I, L or U), and groups it as you type.
- **Setup:** "Save your recovery key" cannot be skipped. Continue stays disabled until Print… or "Save as a file…" is used. The printed page shows the key sheet only, with the date it was made.
- **Forgot password:** the recovery key, then "Choose a new password" (at least 6 characters, typed twice, Show password). It opens with "Your new password is set."
- **Key missing on this Mac** (`#nokey`): the same key screen, explaining why, with no Back.
- **Settings** (band button, or Cmd-,): Password section to turn it on, change it, or turn it off (each needs the current one), in the shared form dialog. Turning it off says the accounts stay encrypted. Recovery key section: when it was saved, plus "Make a new recovery key…", which shows the new key with Cancel and warns that the old key stops working on Continue.

## Follow-ups

- Real crypto belongs to data-store ticket 01: SQLCipher, an Argon2id-wrapped key, a Keychain entry when the password is off, and a key-file check. The prototype compares strings in memory.
- Print and save use the browser here; in Tauri they become the native print sheet and the native save panel.
- No "Lock now" and no auto-lock after idle time. Add them only if asked; for one user on his own Mac, they add prompts without protecting against much.
