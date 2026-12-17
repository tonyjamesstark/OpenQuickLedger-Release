# 01: Encrypt the local database at rest

**What to build:** The app's SQLite store (PLAN §6, `crates/core` store) and every copy of it (the `VACUUM INTO` backups, the Phase 1 `qmac-reader` output) is encrypted on disk. The user never types a key in normal use.

**Blocked by:** Decision gate C or E (PLAN §3). If C (Moneydance) is chosen, this narrows to the `qmac-reader` output and the import copy.

**Status:** done (full-app PLAN step 4; the Keychain prompts are a Mac hand check)

## Proposed approach

- SQLCipher through `rusqlite`'s `bundled-sqlcipher` feature (BSD-style licence, fine under GPL-3). Same SQL, same schema, one `PRAGMA key` on open.
- Key: 256-bit random, stored in the macOS login Keychain, so opening the app needs no password.
- Recovery: a printable recovery key shown once at setup, for "Keychain lost" or "new Mac". Without it, a lost key loses the data, so setup does not finish until it is printed or saved.
- Backups: `VACUUM INTO` on an SQLCipher connection writes an encrypted copy with the same key. Verify it does, and that a backup opens on its own with the recovery key.
- App password (optional, set in Settings, off until the user turns it on). When on, the database key is wrapped with a key derived from the password (Argon2id) and the Keychain holds only the wrapped key, so the file cannot be opened without the password or the recovery key. Asked once per launch; changing or removing it rewraps the key without re-encrypting the database. Wrong-password message in plain words, no lockout.
- Temp files: SQLite set to `temp_store=MEMORY`. The import copy of the `.quicken` bundle and any staging database are deleted when an import finishes or fails, and swept on the next launch if the app crashed. CSV/QIF/PDF exports are written where the user chooses and stay plaintext by design.

## Decisions (2026-12-10)

- Worth doing despite FileVault: covers backups, synced folders and copies sent to the developer.
- Add the optional app password (above).
- Keychain "allow access" prompts after unsigned rebuilds are accepted; no workaround.
- Delete temp files (above).

## Checklist

- [x] Store opens only with the key; `sqlite3` on the file reports "file is not a database"
- [x] Key created on first run and stored in the Keychain; second run opens with no prompt
- [x] Recovery key opens the store and a backup on a machine without the Keychain entry
- [x] Backups are encrypted (checked with `sqlite3` as above)
- [x] App password: on, off, change; wrong password refused; recovery key still opens the store with a password set
- [x] No plaintext left after import (success, failure, and crash then relaunch): only the encrypted store and backups remain in the app's data folder
- [x] Plain-words error when the key is missing, with the recovery-key path (interface ticket 08)
- [x] Encryption overhead measured on a register of realistic size (pstack `benchmark-checklist`)

Done on branch `mvc`; design, tests and measurements in `../store-plan.md`. Mac hand checks (Keychain prompts on
unsigned builds) remain with the PR build. Setup ends on the recovery key screen and finishes only once the
key is printed or saved.
