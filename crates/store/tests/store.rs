use std::path::{Path, PathBuf};

use oql_core::{Lock, Opened, Refused, Secret, Store};
use oql_store::keychain::MemKeychain;
use oql_store::SqlStore;

const REC: &str = "K7QM4TRX9W2HPZ3N6YDF8BCA";

fn dir(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("store-{name}"));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn store(d: &Path, kc: &MemKeychain) -> SqlStore {
    SqlStore::new(d, Box::new(kc.clone()))
}

fn book(o: Opened) -> String {
    match o {
        Opened::Book(j) => j,
        Opened::Fresh => panic!("fresh"),
        Opened::Locked(l) => panic!("locked {l:?}"),
    }
}

/// Opening `path` as plain SQLite: what anyone without the key gets.
fn plain_read(path: &Path) -> Result<i64, String> {
    let c = rusqlite::Connection::open(path).map_err(|e| e.to_string())?;
    c.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get(0)).map_err(|e| e.to_string())
}

#[test]
fn the_book_is_encrypted_and_reopens_with_the_keychain_key() {
    let d = dir("basic");
    let kc = MemKeychain::default();
    let mut s = store(&d, &kc);
    assert!(matches!(s.open().unwrap(), Opened::Fresh));
    assert!(kc.get_key().is_some(), "a key is made on first run");
    s.save(r#"{"hello":"Kroger"}"#).unwrap();
    s.save(r#"{"hello":"Kroger 2"}"#).unwrap();
    drop(s);
    assert_eq!(plain_read(&d.join("book.db")).unwrap_err(), "file is not a database");
    let raw = std::fs::read(d.join("book.db")).unwrap();
    assert!(!raw.windows(6).any(|w| w == b"Kroger"), "no plain text in the file");
    assert_eq!(book(store(&d, &kc).open().unwrap()), r#"{"hello":"Kroger 2"}"#);
}

#[test]
fn with_the_password_on_only_the_password_or_the_recovery_key_opens_it() {
    let d = dir("password");
    let kc = MemKeychain::default();
    let mut s = store(&d, &kc);
    s.open().unwrap();
    s.save("{}").unwrap();
    s.set_recovery(REC).unwrap();
    s.set_password(Some("maple street")).unwrap();
    assert!(kc.get_key().is_none(), "the Keychain no longer holds the key");
    let mut s = store(&d, &kc);
    assert!(matches!(s.open().unwrap(), Opened::Locked(Lock::Password)));
    assert_eq!(s.unlock(Secret::Password("oak street")).unwrap_err(), Refused::Wrong);
    assert_eq!(s.unlock(Secret::Password("maple street")).unwrap(), "{}");
    let mut s = store(&d, &kc);
    s.open().unwrap();
    assert_eq!(s.unlock(Secret::Recovery(REC)).unwrap(), "{}", "the recovery key still opens it");
    s.set_password(Some("elm road")).unwrap();
    let mut s = store(&d, &kc);
    s.open().unwrap();
    assert_eq!(s.unlock(Secret::Password("maple street")).unwrap_err(), Refused::Wrong, "the old password stops working");
    assert_eq!(s.unlock(Secret::Password("elm road")).unwrap(), "{}");
    s.set_password(None).unwrap();
    assert_eq!(book(store(&d, &kc).open().unwrap()), "{}", "password off: opens without asking");
}

#[test]
fn on_a_mac_without_the_key_the_recovery_key_opens_it() {
    let d = dir("newmac");
    let mut s = store(&d, &MemKeychain::default());
    s.open().unwrap();
    s.save("{}").unwrap();
    s.set_recovery(REC).unwrap();
    let kc = MemKeychain::default();
    let mut s = store(&d, &kc);
    assert!(matches!(s.open().unwrap(), Opened::Locked(Lock::NoKey)));
    assert_eq!(s.unlock(Secret::Password("anything")).unwrap_err(), Refused::Wrong);
    assert_eq!(s.unlock(Secret::Recovery("K7QM4TRX9W2HPZ3N6YDF8BCB")).unwrap_err(), Refused::Wrong);
    assert_eq!(s.unlock(Secret::Recovery(REC)).unwrap(), "{}");
    s.remember().unwrap();
    assert_eq!(book(store(&d, &kc).open().unwrap()), "{}");
}

#[test]
fn without_the_key_or_a_recovery_key_it_says_so() {
    let d = dir("lost");
    let mut s = store(&d, &MemKeychain::default());
    s.open().unwrap();
    s.save("{}").unwrap();
    let e = store(&d, &MemKeychain::default()).open().err().unwrap();
    assert!(e.contains("no recovery key was made"), "{e}");
    std::fs::write(d.join("book.keys"), "{ not json").unwrap();
    assert!(store(&d, &MemKeychain::default()).open().err().unwrap().contains("damaged"));
    let mut s = store(&d, &MemKeychain::default());
    assert!(matches!(s.unlock(Secret::Recovery(REC)), Err(Refused::Failed(_))));
}

#[test]
fn daily_backups_are_encrypted_kept_for_two_weeks_and_open_with_the_recovery_key() {
    let d = dir("backups");
    let kc = MemKeychain::default();
    let mut s = store(&d, &kc);
    s.open().unwrap();
    s.save(r#"{"day":0}"#).unwrap();
    s.set_recovery("OLDKEY").unwrap();
    for day in 1..=16 {
        let mut s = store(&d, &kc);
        s.today = Some(format!("2026-12-{day:02}"));
        s.open().unwrap();
        s.save(&format!(r#"{{"day":{day}}}"#)).unwrap();
    }
    let s = store(&d, &kc);
    let all = s.backups().unwrap();
    assert_eq!(all.len(), oql_store::BACKUPS);
    assert!(all[0].ends_with("book-2026-12-03.db") && all[13].ends_with("book-2026-12-16.db"), "{all:?}");
    assert_eq!(plain_read(&all[0]).unwrap_err(), "file is not a database");
    assert!(std::fs::read_dir(s.backups_dir()).unwrap().count() == 28, "each backup has its keys, nothing else");

    // A new recovery key opens the old backups too.
    let mut s = store(&d, &kc);
    s.open().unwrap();
    s.set_recovery(REC).unwrap();
    let elsewhere = dir("restored");
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::fs::copy(&all[0], elsewhere.join("book.db")).unwrap();
    std::fs::copy(all[0].with_extension("keys"), elsewhere.join("book.keys")).unwrap();
    let mut r = store(&elsewhere, &MemKeychain::default());
    assert!(matches!(r.open().unwrap(), Opened::Locked(Lock::NoKey)));
    assert_eq!(r.unlock(Secret::Recovery("OLDKEY")).unwrap_err(), Refused::Wrong);
    assert_eq!(r.unlock(Secret::Recovery(REC)).unwrap(), r#"{"day":2}"#, "the backup made on the 3rd holds the 2nd's book");
}

#[test]
fn a_book_json_from_before_becomes_the_encrypted_store() {
    let d = dir("migrate");
    std::fs::create_dir_all(&d).unwrap();
    for n in ["book.json", "book.json.bak"] {
        std::fs::write(d.join(n), r#"{"from":"before"}"#).unwrap();
    }
    let kc = MemKeychain::default();
    assert_eq!(book(store(&d, &kc).open().unwrap()), r#"{"from":"before"}"#);
    assert!(!d.join("book.json").exists() && !d.join("book.json.bak").exists(), "no plain copy is left");
    assert_eq!(book(store(&d, &kc).open().unwrap()), r#"{"from":"before"}"#);
    assert_eq!(plain_read(&d.join("book.db")).unwrap_err(), "file is not a database");
}
