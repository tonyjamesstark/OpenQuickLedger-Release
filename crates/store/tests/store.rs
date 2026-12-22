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

/// A saved book the app reads, told apart from another by `n`.
fn good(n: i64) -> String {
    oql_core::model::Book { seq: n, ..Default::default() }.to_json()
}

fn store_on(d: &Path, kc: &MemKeychain, today: &str) -> SqlStore {
    let mut s = store(d, kc);
    s.today = Some(today.into());
    s
}

fn names(d: &Path) -> Vec<String> {
    let mut v: Vec<String> =
        std::fs::read_dir(d).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into()).collect();
    v.sort();
    v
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
    assert_eq!(
        s.unlock(Secret::Password("maple street")).unwrap_err(),
        Refused::Wrong,
        "the old password stops working"
    );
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
    s.save(&good(0)).unwrap();
    s.set_recovery("OLDKEY").unwrap();
    for day in 1..=16 {
        let mut s = store(&d, &kc);
        s.today = Some(format!("2026-12-{day:02}"));
        s.open().unwrap();
        s.save(&good(day)).unwrap();
    }
    let s = store(&d, &kc);
    let all = s.backups().unwrap();
    assert_eq!(all.len(), oql_store::BACKUPS);
    assert!(all[0].ends_with("book-2026-12-03.db") && all[13].ends_with("book-2026-12-16.db"), "{all:?}");
    assert_eq!(plain_read(&all[0]).unwrap_err(), "file is not a database");
    assert!(std::fs::read_dir(s.backups_dir()).unwrap().count() == 28, "each backup has its keys, nothing else");

    // A new recovery key opens the old backups too.
    let mut s = store_on(&d, &kc, "2026-12-16");
    s.open().unwrap();
    s.set_recovery(REC).unwrap();
    let elsewhere = dir("restored");
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::fs::copy(&all[0], elsewhere.join("book.db")).unwrap();
    std::fs::copy(all[0].with_extension("keys"), elsewhere.join("book.keys")).unwrap();
    let mut r = store(&elsewhere, &MemKeychain::default());
    assert!(matches!(r.open().unwrap(), Opened::Locked(Lock::NoKey)));
    assert_eq!(r.unlock(Secret::Recovery("OLDKEY")).unwrap_err(), Refused::Wrong);
    assert_eq!(r.unlock(Secret::Recovery(REC)).unwrap(), good(2), "the backup made on the 3rd holds the 2nd's book");
}

#[test]
fn a_book_json_from_before_becomes_the_encrypted_store() {
    let d = dir("migrate");
    std::fs::create_dir_all(&d).unwrap();
    for n in ["book.json", "book.json.bak", "book.json.tmp"] {
        std::fs::write(d.join(n), good(7)).unwrap();
    }
    let kc = MemKeychain::default();
    assert_eq!(book(store(&d, &kc).open().unwrap()), good(7));
    assert!(
        !d.join("book.json").exists() && !d.join("book.json.bak").exists() && !d.join("book.json.tmp").exists(),
        "no plain copy is left"
    );
    assert_eq!(book(store(&d, &kc).open().unwrap()), good(7));
    assert_eq!(plain_read(&d.join("book.db")).unwrap_err(), "file is not a database");
}

#[test]
fn a_book_json_that_does_not_read_is_handed_over_and_nothing_is_deleted_or_made() {
    let d = dir("migrate-damaged");
    std::fs::create_dir_all(&d).unwrap();
    let bad = r#"{"seq": 3, "accounts": [trunc"#;
    std::fs::write(d.join("book.json"), bad).unwrap();
    std::fs::write(d.join("book.json.bak"), good(3)).unwrap();
    std::fs::write(d.join("book.json.tmp"), "half").unwrap();
    let kc = MemKeychain::default();
    assert_eq!(book(store(&d, &kc).open().unwrap()), bad, "the core shows its damage message for this");
    let kept = ["book.json", "book.json.bak", "book.json.tmp"];
    assert_eq!(names(&d), kept, "no book.db was made and nothing was deleted");
    assert_eq!(book(store(&d, &kc).open().unwrap()), bad, "a later open still finds book.json");
    assert_eq!(names(&d), kept);
}

#[test]
fn a_store_a_crash_left_empty_migrates_book_json_again() {
    let d = dir("migrate-crash");
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("book.json"), good(4)).unwrap();
    let kc = MemKeychain::default();
    store(&d, &kc).open().unwrap();
    // The state a crash leaves between making book.db and its first save: the table exists, empty.
    let c = oql_store::connect(&d.join("book.db"), &kc.get_key().unwrap(), false).unwrap();
    c.execute_batch("DELETE FROM doc").unwrap();
    drop(c);
    std::fs::write(d.join("book.json"), good(4)).unwrap();
    assert_eq!(book(store(&d, &kc).open().unwrap()), good(4));
    assert!(!d.join("book.json").exists());
    assert_eq!(book(store(&d, &kc).open().unwrap()), good(4));
}

#[test]
fn a_zero_byte_book_db_migrates_book_json_else_is_damage_when_backups_exist_else_fresh() {
    let d = dir("zero-byte");
    let kc = MemKeychain::default();
    let mut s = store_on(&d, &kc, "2026-12-01");
    s.open().unwrap();
    s.save(&good(1)).unwrap();
    drop(s);
    assert!(matches!(store_on(&d, &kc, "2026-12-01").open().unwrap(), Opened::Book(_)));
    std::fs::write(d.join("book.db"), b"").unwrap();
    let e = store_on(&d, &kc, "2026-12-02").open().err().unwrap();
    assert!(e.contains("damaged") && e.contains("backups folder"), "{e}");
    std::fs::write(d.join("book.json"), good(9)).unwrap();
    assert_eq!(book(store_on(&d, &kc, "2026-12-02").open().unwrap()), good(9));
    assert!(!d.join("book.json").exists());

    let d = dir("zero-byte-fresh");
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("book.db"), b"").unwrap();
    assert!(matches!(store_on(&d, &kc, "2026-12-02").open().unwrap(), Opened::Fresh));
}

#[test]
fn a_book_db_without_a_doc_table_or_a_saved_book_is_damage_when_backups_exist() {
    let d = dir("no-doc");
    let kc = MemKeychain::default();
    let mut s = store_on(&d, &kc, "2026-12-01");
    s.open().unwrap();
    s.save(&good(1)).unwrap();
    drop(s);
    store_on(&d, &kc, "2026-12-01").open().unwrap();
    let c = oql_store::connect(&d.join("book.db"), &kc.get_key().unwrap(), false).unwrap();
    c.execute_batch("DROP TABLE doc").unwrap();
    drop(c);
    let e = store_on(&d, &kc, "2026-12-02").open().err().unwrap();
    assert!(e.contains("damaged") && e.contains("backups folder"), "{e}");
    std::fs::remove_dir_all(d.join("backups")).unwrap();
    assert!(matches!(store_on(&d, &kc, "2026-12-02").open().unwrap(), Opened::Fresh), "no backups: a first run");
}

#[test]
fn a_damaged_book_never_pushes_good_backups_out() {
    let d = dir("rollover");
    let kc = MemKeychain::default();
    for day in 1..=14 {
        let mut s = store_on(&d, &kc, &format!("2027-01-{day:02}"));
        s.open().unwrap();
        s.save(&good(day)).unwrap();
    }
    let damaged = r#"{"v":2,"accounts":"moved"}"#;
    let mut s = store_on(&d, &kc, "2027-01-14");
    s.open().unwrap();
    s.save(damaged).unwrap();
    let before = store_on(&d, &kc, "2027-01-14").backups().unwrap();
    for day in 15..=34 {
        let mut s = store_on(&d, &kc, &format!("2027-01-{day:02}"));
        assert_eq!(book(s.open().unwrap()), damaged);
    }
    assert_eq!(store_on(&d, &kc, "2027-01-14").backups().unwrap(), before, "backups are as they were");
    let key = kc.get_key().unwrap();
    for b in &before {
        let c = oql_store::connect(b, &key, false).unwrap();
        let j: String = c.query_row("SELECT json FROM doc", [], |r| r.get(0)).unwrap();
        assert!(oql_core::model::Book::from_json(&j).is_ok(), "{b:?}");
    }
}

#[test]
fn a_second_open_on_the_same_day_keeps_the_first_backup_of_that_day() {
    let d = dir("same-day");
    let kc = MemKeychain::default();
    let mut s = store_on(&d, &kc, "2026-12-01");
    s.open().unwrap();
    s.save(&good(1)).unwrap();
    store_on(&d, &kc, "2026-12-01").open().unwrap();
    let mut s = store_on(&d, &kc, "2026-12-01");
    s.open().unwrap();
    s.save(&good(2)).unwrap();
    store_on(&d, &kc, "2026-12-01").open().unwrap();
    let all = store_on(&d, &kc, "2026-12-01").backups().unwrap();
    assert_eq!(all.len(), 1);
    let c = oql_store::connect(&all[0], &kc.get_key().unwrap(), false).unwrap();
    let j: String = c.query_row("SELECT json FROM doc", [], |r| r.get(0)).unwrap();
    assert_eq!(j, good(1), "the day's first backup was not replaced");
}

#[test]
fn a_keychain_that_cannot_be_read_is_a_missing_key() {
    use oql_store::keychain::Keychain;
    struct Broken;
    impl Keychain for Broken {
        fn get(&self) -> Result<Option<oql_store::wrap::Key>, String> {
            Err("the Keychain is locked".into())
        }
        fn set(&self, _: &oql_store::wrap::Key) -> Result<(), String> {
            Ok(())
        }
        fn delete(&self) -> Result<(), String> {
            Ok(())
        }
    }
    let broken = || SqlStore::new(&dir("never"), Box::new(Broken));
    assert_eq!(broken().open().err().unwrap(), "the Keychain is locked", "a new book can't keep its key");

    let d = dir("keychain-error");
    let kc = MemKeychain::default();
    let mut s = store(&d, &kc);
    s.open().unwrap();
    s.save(&good(1)).unwrap();
    s.set_recovery(REC).unwrap();
    assert!(matches!(SqlStore::new(&d, Box::new(Broken)).open().unwrap(), Opened::Locked(Lock::NoKey)));
    s.set_password(Some("maple street")).unwrap();
    let mut s = SqlStore::new(&d, Box::new(Broken));
    assert!(matches!(s.open().unwrap(), Opened::Locked(Lock::Password)));
    assert_eq!(s.unlock(Secret::Password("maple street")).unwrap(), good(1));
}

#[test]
fn a_book_keys_file_that_cannot_be_read_is_an_error_not_a_missing_one() {
    let d = dir("keys-unreadable");
    let kc = MemKeychain::default();
    let mut s = store(&d, &kc);
    s.open().unwrap();
    s.save("{}").unwrap();
    std::fs::create_dir(d.join("book.keys")).unwrap();
    assert!(s.keys().is_err(), "a folder where book.keys should be is not 'no keys yet'");
    let e = store(&d, &MemKeychain::default()).open().err().unwrap();
    assert!(!e.contains("no recovery key was made"), "{e}");
}

#[test]
fn a_backups_path_that_is_a_file_is_reported() {
    let d = dir("backups-file");
    let mut s = store(&d, &MemKeychain::default());
    s.open().unwrap();
    s.save("{}").unwrap();
    std::fs::write(d.join("backups"), "not a folder").unwrap();
    assert!(s.backups().is_err());
    assert!(s.set_recovery(REC).is_err(), "keys are not reported written when the backups can't be listed");
}

#[test]
fn a_damaged_book_table_is_reported_instead_of_opening_empty() {
    let d = dir("damaged-doc");
    let kc = MemKeychain::default();
    let mut s = store(&d, &kc);
    s.open().unwrap();
    s.save(r#"{"a":1}"#).unwrap();
    drop(s);
    let c = oql_store::connect(&d.join("book.db"), &kc.get_key().unwrap(), false).unwrap();
    c.execute_batch("DROP TABLE doc; CREATE TABLE doc (id INTEGER)").unwrap();
    drop(c);
    let e = store(&d, &kc).open().err().unwrap();
    assert!(e.contains("json"), "{e}");
}

#[test]
fn a_key_already_in_the_keychain_is_used_for_a_new_book() {
    let d = dir("preset-key");
    let kc = MemKeychain::default();
    let key = oql_store::wrap::random::<32>();
    oql_store::keychain::Keychain::set(&kc, &key).unwrap();
    let mut s = store(&d, &kc);
    assert!(matches!(s.open().unwrap(), Opened::Fresh));
    s.save("{}").unwrap();
    assert_eq!(kc.get_key(), Some(key), "the key was not replaced");
    assert_eq!(book(store(&d, &kc).open().unwrap()), "{}");
}

#[test]
fn a_keychain_key_that_does_not_open_the_book_leaves_it_locked() {
    let d = dir("wrong-key");
    let kc = MemKeychain::default();
    let mut s = store(&d, &kc);
    s.open().unwrap();
    s.save("{}").unwrap();
    s.set_recovery(REC).unwrap();
    s.set_password(Some("maple street")).unwrap();
    drop(s);
    oql_store::keychain::Keychain::set(&kc, &oql_store::wrap::random::<32>()).unwrap();
    let mut s = store(&d, &kc);
    assert!(matches!(s.open().unwrap(), Opened::Locked(Lock::Password)));
    assert_eq!(s.unlock(Secret::Password("maple street")).unwrap(), "{}");
}

#[test]
fn unlocking_a_file_that_holds_no_accounts_says_so() {
    let d = dir("empty-doc");
    let kc = MemKeychain::default();
    let mut s = store(&d, &kc);
    s.open().unwrap();
    s.save("{}").unwrap();
    s.set_recovery(REC).unwrap();
    drop(s);
    let c = oql_store::connect(&d.join("book.db"), &kc.get_key().unwrap(), false).unwrap();
    c.execute("DELETE FROM doc", []).unwrap();
    drop(c);
    let mut s = store(&d, &MemKeychain::default());
    assert!(matches!(s.open().unwrap(), Opened::Locked(Lock::NoKey)));
    assert_eq!(s.unlock(Secret::Recovery(REC)).unwrap_err(), Refused::Failed("the file holds no accounts".into()));
}

#[test]
fn a_key_file_that_is_really_a_folder_is_an_error_to_read_and_to_delete() {
    use oql_store::keychain::{FileKeychain, Keychain};
    let d = dir("keychain-folder");
    std::fs::create_dir_all(d.join("keychain")).unwrap();
    let kc = FileKeychain(d.join("keychain"));
    assert!(kc.get().is_err());
    assert!(kc.delete().is_err());
}
