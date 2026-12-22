use std::path::PathBuf;

use qmac_reader::{fixture, read, ReadError, Status};

fn scratch(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("qmac-{name}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn fixture_bundle(name: &str) -> PathBuf {
    let b = scratch(name).join("Home.quicken2017");
    fixture::bundle(&b).unwrap();
    b
}

#[test]
fn the_fixture_reads_as_quicken_shows_it() {
    let (q, report) = read(&fixture_bundle("reads")).unwrap();
    let acct = |n: &str| q.accounts.iter().find(|a| a.name == n).unwrap();
    let bal = |n: &str| acct(n).opening + acct(n).txns.iter().map(|t| t.amt).sum::<i64>();
    assert_eq!(bal("Everyday Checking"), 121_549);
    assert_eq!(bal("Rewards Visa"), 34_605);
    assert_eq!(bal("House"), 35_000_000);
    assert_eq!(bal("Car Loan"), -1_165_000);
    assert!(!acct("Old Credit Union").active);
    assert!(q.accounts.iter().all(|a| a.name != "Deleted One"));

    let ck = acct("Everyday Checking");
    let mortgage = ck.txns.iter().find(|t| t.num == "1043").unwrap();
    assert_eq!(mortgage.payee, "Mr. Cooper");
    assert_eq!(mortgage.lines.iter().map(|l| l.amt).collect::<Vec<_>>(), [-110_240, -21_048, -30_000]);
    assert_eq!(mortgage.lines[0].memo, "interest");
    assert_eq!(ck.txns.iter().find(|t| t.amt == -1220).unwrap().payee, "Corner Café");
    assert_eq!(ck.txns.iter().find(|t| t.amt == -9618).unwrap().status, Status::Cleared);
    assert_eq!(ck.txns.first().unwrap().date, "2026-12-01");

    let savings = acct("Rainy Day Savings");
    let to_savings = ck.txns.iter().find(|t| t.amt == -50_000).unwrap();
    assert_eq!(to_savings.pair, Some((savings.pk, savings.txns[0].pk)), "paired by the entries' ZTRANSFER");
    let visa = acct("Rewards Visa");
    let payment = ck.txns.iter().find(|t| t.amt == -45_000).unwrap();
    let back = visa.txns.iter().find(|t| t.amt == 45_000).unwrap();
    assert_eq!(payment.pair, Some((visa.pk, back.pk)), "paired by ZTARGETACCOUNT");
    assert_eq!(back.pair, Some((ck.pk, payment.pk)));
    let car = ck.txns.iter().find(|t| t.amt == -40_000).unwrap();
    let loan = acct("Car Loan");
    assert_eq!(
        (car.lines[1].transfer, car.lines[1].leg),
        (Some(loan.pk), Some(loan.txns[0].pk)),
        "a split's transfer line names its leg"
    );
    assert_eq!(loan.txns[0].pair, Some((ck.pk, car.pk)));

    assert!(q.categories.contains(&"Utilities: Water".to_string()));
    assert!(q.categories.contains(&"Income: Pension".to_string()));
    let water = q.schedules.iter().find(|s| s.payee == "City Water").unwrap();
    assert_eq!((water.amt, water.next.as_str(), water.repeat.as_deref()), (-6840, "2027-01-06", Some("monthly")));
    assert_eq!(water.lines[0].cat, "Utilities: Water");

    assert!(!report.ok(), "the daily rule is one the app doesn't follow");
    assert!(report.text().contains("FREQ=DAILY"));
    assert!(report.text().contains("2 deleted, 1 without an account, 1 investment"));
}

#[test]
fn reading_never_changes_the_file() {
    let b = fixture_bundle("ro");
    let before = std::fs::read(b.join("data")).unwrap();
    let files = || std::fs::read_dir(&b).unwrap().count();
    let n = files();
    read(&b).unwrap();
    read(&b.join("data")).unwrap();
    assert_eq!(std::fs::read(b.join("data")).unwrap(), before);
    assert_eq!(files(), n, "no journal or -wal file was left beside it");
}

#[test]
fn other_files_are_refused_plainly() {
    let d = scratch("refused");
    assert_eq!(read(&d.join("nothing")).unwrap_err(), ReadError::Missing);
    assert_eq!(read(&d).unwrap_err(), ReadError::Missing, "a folder without data");
    std::fs::write(d.join("text"), "not a database at all, or an encrypted one").unwrap();
    assert_eq!(read(&d.join("text")).unwrap_err(), ReadError::NotQuicken);
    rusqlite::Connection::open(d.join("other.sqlite")).unwrap().execute_batch("CREATE TABLE t (x)").unwrap();
    assert_eq!(read(&d.join("other.sqlite")).unwrap_err(), ReadError::NotQuicken);
}

#[test]
fn odd_paths_open() {
    let b = scratch("odd").join("My Money #1 ?%& Café.quicken2017");
    fixture::bundle(&b).unwrap();
    assert!(read(&b).is_ok());
}

#[test]
fn changes_still_in_the_wal_are_read_and_the_original_is_untouched() {
    let b = fixture_bundle("wal");
    let live = rusqlite::Connection::open(b.join("data")).unwrap();
    live.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(())).unwrap();
    live.execute_batch("PRAGMA wal_autocheckpoint = 0; UPDATE ZACCOUNT SET ZNAME = 'Renamed In Wal' WHERE Z_PK = 2")
        .unwrap();
    assert!(b.join("data-wal").metadata().unwrap().len() > 0, "Quicken still open: the change is only in the wal");
    let files = |d: &PathBuf| {
        let mut v: Vec<_> = std::fs::read_dir(d)
            .unwrap()
            .map(|e| {
                let p = e.unwrap().path();
                (p.clone(), std::fs::read(&p).unwrap())
            })
            .collect();
        v.sort();
        v
    };
    let before = files(&b);
    let (q, _) = read(&b).unwrap();
    assert!(q.accounts.iter().any(|a| a.name == "Renamed In Wal"));
    assert!(files(&b) == before, "every file in the bundle is byte for byte the same");
    drop(live);
}

#[test]
fn a_closed_file_keeps_its_store_as_catalog() {
    let b = fixture_bundle("catalog");
    std::fs::rename(b.join("data"), b.join("catalog")).unwrap();
    assert!(read(&b).is_ok());
}

#[test]
fn a_copy_left_by_a_crash_is_swept_and_a_live_one_is_not() {
    let tmp = std::env::temp_dir();
    let left = tmp.join("openquickledger-quicken-0-1-0");
    let recent = tmp.join("openquickledger-quicken-0-2-0");
    let live = tmp.join(format!("openquickledger-quicken-{}-1-0", std::process::id()));
    for d in [&left, &recent, &live] {
        std::fs::create_dir_all(d).unwrap();
        std::fs::write(d.join("data"), "a plain copy").unwrap();
    }
    let hours_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(2 * 3600);
    std::fs::File::open(&left).unwrap().set_modified(hours_ago).unwrap();
    qmac_reader::sweep();
    assert!(!left.exists(), "left by a crash hours ago");
    assert!(recent.exists(), "another process may still be reading it");
    assert!(live.exists(), "this process's own");
    std::fs::remove_dir_all(&live).unwrap();
    std::fs::remove_dir_all(&recent).unwrap();
}
