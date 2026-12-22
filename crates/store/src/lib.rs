//! The book on disk: an SQLCipher file opened with a random key kept in the Keychain, a `book.keys` file with
//! that key wrapped by the recovery key and the password, and daily encrypted backups.
//! `.scratch/data-store/store-plan.md`.

pub mod keychain;
pub mod wrap;

use std::path::{Path, PathBuf};

use oql_core::model::Book;
use oql_core::{Lock, Opened, Refused, Secret, Store};
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};

use keychain::Keychain;
use wrap::{key_hex, Key, Wrap};

/// How many daily backups are kept.
pub const BACKUPS: usize = 14;

#[derive(Serialize, Deserialize, Default, Debug, Clone)]
pub struct Keys {
    pub v: u32,
    pub recovery: Option<Wrap>,
    pub password: Option<Wrap>,
}

pub struct SqlStore {
    dir: PathBuf,
    keychain: Box<dyn Keychain>,
    key: Option<Key>,
    conn: Option<Connection>,
    /// Today's date for naming backups; the system's UTC date unless a test sets it.
    pub today: Option<String>,
}

/// Opens `path` with `key`; Err when the key doesn't open it (SQLCipher: "file is not a database").
pub fn connect(path: &Path, key: &Key, create: bool) -> Result<Connection, String> {
    let mut flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    if create {
        flags |= OpenFlags::SQLITE_OPEN_CREATE;
    }
    let c = Connection::open_with_flags(path, flags).map_err(|e| e.to_string())?;
    c.execute_batch(&format!("PRAGMA key = \"x'{}'\"; PRAGMA temp_store = MEMORY;", key_hex(key)))
        .map_err(|e| e.to_string())?;
    c.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0)).map_err(|e| e.to_string())?;
    Ok(c)
}

fn utc_today() -> String {
    let days =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() / 86_400).unwrap_or(0)
            as i64;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{m:02}-{d:02}", yoe + era * 400 + i64::from(m <= 2))
}

/// Writes a file whole or not at all: a temp file, flushed, renamed into place.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let tmp = path.with_extension("tmp");
    let mut f = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
    f.write_all(bytes).and_then(|_| f.sync_all()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

impl SqlStore {
    /// The store in `dir` (the app's data folder).
    pub fn new(dir: &Path, keychain: Box<dyn Keychain>) -> SqlStore {
        SqlStore { dir: dir.to_path_buf(), keychain, key: None, conn: None, today: None }
    }

    pub fn db_path(&self) -> PathBuf {
        self.dir.join("book.db")
    }

    fn keys_path(&self) -> PathBuf {
        self.dir.join("book.keys")
    }

    pub fn backups_dir(&self) -> PathBuf {
        self.dir.join("backups")
    }

    pub fn keys(&self) -> Result<Keys, String> {
        match std::fs::read_to_string(self.keys_path()) {
            Ok(t) => serde_json::from_str(&t).map_err(|_| "the book.keys file is damaged".to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Keys { v: 1, ..Keys::default() }),
            Err(e) => Err(e.to_string()),
        }
    }

    /// Writes book.keys, and the same into every backup's .keys: a backup opens with today's recovery key and
    /// password, not only with the ones it was made under (the database key never changes).
    fn write_keys(&self, k: &Keys) -> Result<(), String> {
        let text = serde_json::to_string_pretty(k).unwrap();
        write_atomic(&self.keys_path(), text.as_bytes())?;
        for b in self.backups()? {
            write_atomic(&b.with_extension("keys"), text.as_bytes())?;
        }
        Ok(())
    }

    /// The backup databases, oldest first.
    pub fn backups(&self) -> Result<Vec<PathBuf>, String> {
        let mut v: Vec<PathBuf> = match std::fs::read_dir(self.backups_dir()) {
            Ok(rd) => rd
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|x| x == "db"))
                .collect(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec![],
            Err(e) => return Err(e.to_string()),
        };
        v.sort();
        Ok(v)
    }

    fn conn(&mut self, create: bool) -> Result<&Connection, String> {
        if self.conn.is_none() {
            let key = self.key.ok_or("the book is locked")?;
            let c = connect(&self.db_path(), &key, create)?;
            c.execute_batch("CREATE TABLE IF NOT EXISTS doc (id INTEGER PRIMARY KEY CHECK (id = 1), json TEXT NOT NULL, saved TEXT)")
                .map_err(|e| e.to_string())?;
            self.conn = Some(c);
        }
        Ok(self.conn.as_ref().unwrap())
    }

    fn read_doc(&mut self) -> Result<Option<String>, String> {
        let c = self.conn(false)?;
        match c.query_row("SELECT json FROM doc WHERE id = 1", [], |r| r.get(0)) {
            Ok(j) => Ok(Some(j)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    /// Today's backup, if there isn't one yet: an encrypted copy (same key) and the keys beside it.
    fn backup(&mut self) -> Result<(), String> {
        let today = self.today.clone().unwrap_or_else(utc_today);
        let dir = self.backups_dir();
        let path = dir.join(format!("book-{today}.db"));
        if path.exists() {
            return Ok(());
        }
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let key = self.key.ok_or("the book is locked")?;
        let tmp = dir.join(format!("book-{today}.part"));
        let _ = std::fs::remove_file(&tmp);
        // Its own connection: ATTACH creates the file only on a connection opened with the create flag.
        let c = connect(&self.db_path(), &key, true)?;
        let lit = tmp.to_string_lossy().replace('\'', "''");
        c.execute_batch(&format!(
            "ATTACH DATABASE '{lit}' AS b KEY \"x'{}'\"; SELECT sqlcipher_export('b'); DETACH DATABASE b;",
            key_hex(&key)
        ))
        .map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
        let keys = std::fs::read(self.keys_path())
            .unwrap_or_else(|_| serde_json::to_vec(&Keys { v: 1, ..Keys::default() }).unwrap());
        write_atomic(&path.with_extension("keys"), &keys)?;
        let all = self.backups()?;
        for old in &all[..all.len().saturating_sub(BACKUPS)] {
            let _ = std::fs::remove_file(old);
            let _ = std::fs::remove_file(old.with_extension("keys"));
        }
        Ok(())
    }

    /// Opened with `key`: the book, or Fresh when nothing was saved in it yet. Today's backup is made only
    /// when the saved document reads as a book, so a damaged one never pushes good backups out.
    fn opened(&mut self, key: Key) -> Result<Opened, String> {
        self.key = Some(key);
        self.conn = None;
        match self.read_doc()? {
            Some(doc) => {
                if Book::from_json(&doc).is_ok() {
                    // A backup that fails must not keep the book from opening.
                    let _ = self.backup();
                }
                Ok(Opened::Book(doc))
            }
            None => {
                if let Some(o) = self.migrate()? {
                    return Ok(o);
                }
                if self.backups()?.is_empty() {
                    Ok(Opened::Fresh)
                } else {
                    Err("the saved accounts file is damaged or empty; copies from the last few days are in its \
                        backups folder"
                        .into())
                }
            }
        }
    }

    /// An install from before the store: a book.json that reads becomes book.db; once book.db is read back
    /// equal, the plain copies are deleted. One that doesn't read is handed over as it is (the core calls it
    /// damaged and never saves over it) and nothing is saved or deleted.
    fn migrate(&mut self) -> Result<Option<Opened>, String> {
        let Ok(json) = std::fs::read_to_string(self.dir.join("book.json")) else { return Ok(None) };
        if Book::from_json(&json).is_err() {
            return Ok(Some(Opened::Book(json)));
        }
        self.save(&json)?;
        self.conn = None;
        if self.read_doc()?.as_deref() != Some(json.as_str()) {
            return Err("the accounts could not be moved into the new file; your old file was left as it is".into());
        }
        for n in ["book.json", "book.json.bak", "book.json.tmp"] {
            let _ = std::fs::remove_file(self.dir.join(n));
        }
        Ok(Some(Opened::Book(json)))
    }
}

impl Store for SqlStore {
    fn open(&mut self) -> Result<Opened, String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let found = self.keychain.get();
        if !self.db_path().exists() {
            let key = match found? {
                Some(k) => k,
                None => {
                    let k = wrap::random();
                    self.keychain.set(&k)?;
                    k
                }
            };
            self.key = Some(key);
            self.conn = None;
            return Ok(self.migrate()?.unwrap_or(Opened::Fresh));
        }
        // A Keychain that can't be read is treated like a missing key: the password or recovery key can still open it.
        if let Ok(Some(k)) = found {
            if connect(&self.db_path(), &k, false).is_ok() {
                return self.opened(k);
            }
        }
        let keys = self.keys()?;
        if keys.password.is_some() {
            Ok(Opened::Locked(Lock::Password))
        } else if keys.recovery.is_some() {
            Ok(Opened::Locked(Lock::NoKey))
        } else {
            Err("the key to your accounts isn’t on this Mac and no recovery key was made".into())
        }
    }

    fn save(&mut self, json: &str) -> Result<(), String> {
        let c = self.conn(true)?;
        c.execute(
            "INSERT INTO doc (id, json, saved) VALUES (1, ?1, datetime('now')) \
            ON CONFLICT (id) DO UPDATE SET json = excluded.json, saved = excluded.saved",
            [json],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn unlock(&mut self, secret: Secret) -> Result<String, Refused> {
        let keys = self.keys().map_err(Refused::Failed)?;
        let (text, w) = match secret {
            Secret::Password(p) => (p, keys.password.as_ref().ok_or(Refused::Wrong)?),
            Secret::Recovery(k) => (k, keys.recovery.as_ref().ok_or(Refused::NoRecoveryKey)?),
        };
        let key = wrap::unwrap(text, w).ok_or(Refused::Wrong)?;
        match self.opened(key).map_err(Refused::Failed)? {
            Opened::Book(json) => Ok(json),
            _ => Err(Refused::Failed("the file holds no accounts".into())),
        }
    }

    fn set_recovery(&mut self, key: &str) -> Result<(), String> {
        let k = self.key.ok_or("the book is locked")?;
        let mut keys = self.keys()?;
        keys.recovery = Some(wrap::wrap(key, &k));
        self.write_keys(&keys)
    }

    fn set_password(&mut self, pw: Option<&str>) -> Result<(), String> {
        let k = self.key.ok_or("the book is locked")?;
        let mut keys = self.keys()?;
        keys.password = pw.map(|p| wrap::wrap(p, &k));
        self.write_keys(&keys)?;
        match pw {
            Some(_) => self.keychain.delete(),
            None => self.keychain.set(&k),
        }
    }

    fn remember(&mut self) -> Result<(), String> {
        let k = self.key.ok_or("the book is locked")?;
        self.keychain.set(&k)
    }
}
