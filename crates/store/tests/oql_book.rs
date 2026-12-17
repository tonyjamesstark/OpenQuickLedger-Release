use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use oql_core::Store;
use oql_store::{keychain, SqlStore};

const REC: &str = "K7QM4TRX9W2HPZ3N6YDF8BCA";

fn dir(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("oql-book-{name}"));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn make_book(d: &Path, json: &str) -> SqlStore {
    let mut s = SqlStore::new(d, keychain::platform(d));
    s.open().unwrap();
    s.save(json).unwrap();
    s
}

fn run(args: &[&Path], rest: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_oql-book")).args(args).args(rest).output().unwrap()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn without_a_folder_it_prints_the_usage() {
    let o = run(&[], &[]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("usage: oql-book <data folder>"), "{}", err(&o));
    assert!(out(&o).is_empty());
}

#[test]
fn a_folder_without_a_book_is_named_in_the_error() {
    let d = dir("nobook");
    std::fs::create_dir_all(&d).unwrap();
    let o = run(&[&d], &[]);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).contains(&format!("no book.db in {}", d.display())), "{}", err(&o));
}

#[test]
fn a_saved_book_is_printed_as_it_was_saved() {
    let d = dir("print");
    make_book(&d, r#"{"hello":"Kroger"}"#);
    let o = run(&[&d], &[]);
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(out(&o).trim_end(), r#"{"hello":"Kroger"}"#);
}

#[test]
fn a_book_with_nothing_saved_says_so() {
    let d = dir("fresh");
    let s = make_book(&d, "{}");
    let key = keychain::Keychain::get(&keychain::FileKeychain(d.join("keychain"))).unwrap().unwrap();
    let c = oql_store::connect(&s.db_path(), &key, false).unwrap();
    c.execute("DELETE FROM doc", []).unwrap();
    drop(c);
    let o = run(&[&d], &[]);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).contains("oql-book: nothing saved yet"), "{}", err(&o));
}

#[test]
fn a_book_locked_by_a_password_says_it_is_locked_until_the_secret_is_given() {
    let d = dir("locked");
    let mut s = make_book(&d, r#"{"n":1}"#);
    s.set_recovery(REC).unwrap();
    s.set_password(Some("maple street")).unwrap();
    let o = run(&[&d], &[]);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).contains("locked (Password)"), "{}", err(&o));

    let o = run(&[&d], &["--password", "maple street"]);
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(out(&o).trim_end(), r#"{"n":1}"#);

    let o = run(&[&d], &["--recovery", "k7qm-4trx-9w2h-pz3n-6ydf-8bca"]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert_eq!(out(&o).trim_end(), r#"{"n":1}"#);
}

#[test]
fn a_wrong_password_or_recovery_key_is_refused_with_no_output() {
    let d = dir("wrong");
    let mut s = make_book(&d, "{}");
    s.set_recovery(REC).unwrap();
    s.set_password(Some("maple street")).unwrap();
    for args in [["--password", "oak street"], ["--recovery", "K7QM4TRX9W2HPZ3N6YDF8BCB"]] {
        let o = run(&[&d], &args);
        assert_eq!(o.status.code(), Some(1));
        assert!(err(&o).contains("oql-book: Wrong"), "{}", err(&o));
        assert!(out(&o).is_empty());
    }
}

#[test]
fn a_damaged_keys_file_is_reported_in_plain_words() {
    let d = dir("damaged");
    let mut s = make_book(&d, "{}");
    s.set_recovery(REC).unwrap();
    std::fs::remove_file(d.join("keychain")).unwrap();
    std::fs::write(d.join("book.keys"), "{ not json").unwrap();
    let o = run(&[&d], &[]);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).contains("oql-book: the book.keys file is damaged"), "{}", err(&o));
}
