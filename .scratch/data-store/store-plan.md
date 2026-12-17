# Encrypted store: design and tasks (PLAN step 4, ticket 01)

Replaces `book.json` with an encrypted SQLite file. The user never types a key in normal use.

## Files, in the app's data folder

- `book.db`: SQLCipher (`rusqlite` `bundled-sqlcipher`; CommonCrypto on macOS, libcrypto on Linux), raw
  256-bit key K. One table, `doc(id = 1, json, saved)`: the book is still one JSON document, written in one
  transaction. `temp_store = MEMORY`. ponytail: a relational schema when a query needs one; the document
  shape keeps the controller unchanged.
- `book.keys` (JSON, not secret): K wrapped by the recovery key and, when the password is on, by the password.
  Wrap = Argon2id(secret, random salt) -> 32-byte key, XChaCha20-Poly1305 over K with a random nonce.
  Written to a temp file, flushed, renamed.
- `backups/book-YYYY-MM-DD.db` + `.keys`: `VACUUM INTO` (same key, so encrypted) on the first open each
  day, newest 14 kept. A backup opens on its own with the recovery key. ponytail: not on quit yet.
- Keychain: K, when the password is off. Turning the password on removes it (only the wrapped copy remains);
  turning it off puts it back.
  - macOS: login Keychain (`keyring`, `apple-native`), service `org.openquickledger.app`.
  - Linux (development only): `keychain` file, mode 0600, in the data folder. ponytail.

## Opening

| `book.db` | Keychain K opens it | `book.keys` | Result |
|---|---|---|---|
| none | - | - | Fresh: new K into the Keychain; the file is made on the first save |
| yes | yes | - | the book |
| yes | no | password wrap | Locked: ask the password (Unlock), or the recovery key (Forgot) |
| yes | no | recovery wrap only | Locked: ask the recovery key (NoKey); it puts K back in the Keychain |
| yes | no | nothing | error in plain words: no key and no recovery key |

`book.json` without `book.db` (installs from before): it becomes `book.db`, then `book.json*` are deleted.

## Core

`Store` becomes: `open() -> Opened { Fresh, Book(json), Locked(Lock::{Password, NoKey}) }`,
`unlock(Secret::{Password, Recovery}) -> Result<json, Refused>`, `save(json)`, `set_recovery(key)`,
`set_password(Option<pw>)`, `remember()` (K back into the Keychain). `book.security` stays as the screens' record
(password on, key made, when saved); the store does the cryptography. While locked the session holds an empty
book and saves nothing. Sample mode keeps checking the sample book's hashes (the password walkthrough).

## Tasks

- [x] `crates/store` (`oql_store`): wrap/unwrap, Keychain trait (macOS, Linux file, memory), `SqlStore`,
      backups, migration from `book.json`; tests, including "file is not a database" without the key
- [x] Core: `Store` trait, boot when locked, Unlock / Forgot / NoKey through the store, password on/off/change
      and new recovery key through the store; unit tests with a store that does the same checks
- [x] Shell: `SqlStore` in the app; e2e: the file is unreadable without the key, reopening asks nothing,
      password on -> relaunch asks for it, Keychain gone -> recovery key opens it
- [x] Overhead measured on a register of realistic size (pstack `benchmark-checklist`)
- [x] Ticket 01 checklist and PLAN step 4 updated

## Overhead (2026-12-13, Linux dev box, 8 cores, ext4; `cargo run --release -p oql_store --example bench -- N`)

Median of 21 runs. Each save rewrites the whole book.

| Book | JSON | Save, old book.json | Save, encrypted | Open, encrypted |
|---|---|---|---|---|
| 5,000 transactions | 1.1 MB | 8 ms | 39 ms | 4 ms |
| 20,000 transactions | 4.1 MB | 21 ms | 137 ms | 14 ms |

- The limiter is the page cipher, not the disk: plain SQLite (Python) writes the same 4.1 MB row in 27 ms, and
  WAL instead of the rollback journal only takes the encrypted save to 118 ms, so the journal mode stays.
- Unlock (password or recovery key, Argon2id 64 MiB, t=3) takes 120 ms, once per launch.
- A book of the user's size (a few thousand transactions) saves in well under 50 ms. ponytail: whole-book
  saves; split into rows only if a much bigger book makes saves felt.
