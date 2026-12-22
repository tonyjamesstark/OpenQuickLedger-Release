use std::path::PathBuf;

use qmac_reader::map::Seen;
use qmac_reader::report::{Check, Report};
use qmac_reader::{fixture, read, Quicken};
use rusqlite::Connection;

fn scratch(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("qmac-odd-{name}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn changed(name: &str, sql: &str) -> (Quicken, Report) {
    let b = scratch(name).join("Home.quicken2017");
    fixture::bundle(&b).unwrap();
    Connection::open(b.join("data")).unwrap().execute_batch(sql).unwrap();
    read(&b).unwrap()
}

fn check<'a>(r: &'a Report, name: &str) -> &'a Check {
    r.checks.iter().find(|c| c.name == name).unwrap()
}

fn txn<'a>(q: &'a Quicken, account: &str, amt: i64) -> &'a qmac_reader::Txn {
    q.accounts.iter().find(|a| a.name == account).unwrap().txns.iter().find(|t| t.amt == amt).unwrap()
}

#[test]
fn an_amount_smaller_than_a_cent_is_rounded_and_the_report_says_where() {
    let (q, r) = changed("subcent", "UPDATE ZTRANSACTION SET ZAMOUNT = '-96.184' WHERE Z_PK = 111");
    assert_eq!(txn(&q, "Everyday Checking", -9618).date, "2026-12-04");
    let c = check(&r, "No amount smaller than a cent");
    assert!(!c.ok);
    assert_eq!(c.detail, ["Everyday Checking, 2026-12-04: -96.184"]);
    assert!(r.text().contains("FAIL No amount smaller than a cent"));
}

#[test]
fn an_amount_that_cannot_be_read_counts_as_nothing_and_the_report_says_where() {
    let (q, r) = changed("blobamt", "UPDATE ZTRANSACTION SET ZAMOUNT = x'00ff' WHERE Z_PK = 113");
    let acct = q.accounts.iter().find(|a| a.name == "Everyday Checking").unwrap();
    let t = acct.txns.iter().find(|t| t.pk == 113).unwrap();
    assert_eq!(t.amt, 0);
    assert_eq!(acct.txns.len(), 8);
    let c = check(&r, "Every amount is a number");
    assert!(!c.ok);
    assert_eq!(c.detail, [format!("Everyday Checking, {}: 2 bytes of binary", t.date)]);

    let (_, r) = changed("textamt", "UPDATE ZTRANSACTION SET ZAMOUNT = 'twelve' WHERE Z_PK = 113");
    assert_eq!(check(&r, "Every amount is a number").detail, [format!("Everyday Checking, {}: twelve", t.date)]);
    let (_, r) = changed("nullamt", "UPDATE ZTRANSACTION SET ZAMOUNT = NULL WHERE Z_PK = 113");
    assert!(check(&r, "Every amount is a number").ok);
}

#[test]
fn a_schedule_row_that_names_no_bill_is_ignored() {
    let (q, r) =
        changed("orphan-schedule", "INSERT INTO ZSCHEDULEENTRY (Z_PK, Z_ENT, ZPATTERN) VALUES (3, 41, 'FREQ=HOURLY')");
    assert_eq!(q.schedules.len(), 2);
    assert_eq!(r.seen.rrules, ["FREQ=DAILY;INTERVAL=1"]);
}

#[test]
fn split_lines_that_belong_to_nothing_do_not_change_any_balance() {
    let (base, _) = changed("base", "");
    let (q, _) = changed("orphan-entries", "
        INSERT INTO ZCASHFLOWTRANSACTIONENTRY (Z_PK, Z_ENT, ZPARENT, ZQUICKENID, ZAMOUNT, ZDELETIONCOUNT) VALUES (900, 31, NULL, 7001, '5', 0);
        INSERT INTO ZCASHFLOWTRANSACTIONENTRY (Z_PK, Z_ENT, ZPARENT, ZQUICKENID, ZAMOUNT, ZDELETIONCOUNT) VALUES (901, 31, 122, 7002, '5', 0);
        INSERT INTO ZCASHFLOWTRANSACTIONENTRY (Z_PK, Z_ENT, ZPARENT, ZQUICKENID, ZAMOUNT, ZDELETIONCOUNT) VALUES (902, 31, 111, NULL, '5', 0);");
    let amounts = |q: &Quicken| {
        q.accounts
            .iter()
            .map(|a| (a.name.clone(), a.opening, a.txns.iter().map(|t| t.amt).collect::<Vec<_>>()))
            .collect::<Vec<_>>()
    };
    assert_eq!(amounts(&q), amounts(&base));
}

#[test]
fn an_opening_balance_claimed_by_another_account_is_not_taken_as_this_ones() {
    let (q, _) = changed("opening", "UPDATE ZACCOUNT SET ZOPENINGBALANCEPLACEHOLDER = 100 WHERE Z_PK = 2");
    let ck = q.accounts.iter().find(|a| a.name == "Everyday Checking").unwrap();
    assert_eq!(ck.opening, 0);
    assert!(ck.txns.iter().any(|t| t.pk == 100 && t.amt == 250_000), "it stays an ordinary transaction");
}

#[test]
fn when_posted_and_entered_dates_differ_the_posted_one_is_used_and_counted() {
    let posted = fixture::at("2026-12-12");
    let (q, r) = changed("posted", &format!("UPDATE ZTRANSACTION SET ZPOSTEDDATE = {posted} WHERE Z_PK = 111"));
    assert_eq!(txn(&q, "Everyday Checking", -9618).date, "2026-12-12");
    assert_eq!(r.seen.posted_differs, 1);
    assert!(r.text().contains("posted date differs from entered: 1 (posted used)"));
}

#[test]
fn a_transfer_whose_other_side_is_missing_is_listed_with_its_account_date_and_amount() {
    let (q, r) = changed("unpaired", "UPDATE ZTRANSACTION SET ZTARGETACCOUNT = 2 WHERE Z_PK = 120");
    let c = check(&r, "Every transfer has its other side");
    assert!(!c.ok);
    assert_eq!(c.detail, ["Rewards Visa, 2026-12-07, -61.20"]);
    assert_eq!(txn(&q, "Rewards Visa", -6120).pair, Some((2, 0)), "left unpaired rather than guessed");
}

#[test]
fn split_lines_that_do_not_add_up_to_the_transaction_are_named() {
    let (_, r) = changed(
        "splitsum",
        "UPDATE ZCASHFLOWTRANSACTIONENTRY SET ZAMOUNT = '-200.00' WHERE ZPARENT = 114 AND ZNOTE = 'escrow'",
    );
    let c = check(&r, "Split lines add up to their transaction");
    assert!(!c.ok);
    assert_eq!(c.detail, ["Everyday Checking, 2026-12-09 Mr. Cooper: lines add up to -1602.40, amount -1612.88"]);
}

#[test]
fn a_file_with_accounts_but_no_entity_table_still_reads() {
    let d = scratch("noentities");
    let f = d.join("data");
    Connection::open(&f)
        .unwrap()
        .execute_batch(
            "CREATE TABLE ZACCOUNT (Z_PK INTEGER PRIMARY KEY, ZNAME VARCHAR);
        INSERT INTO ZACCOUNT VALUES (1, 'Only One')",
        )
        .unwrap();
    let (q, r) = read(&f).unwrap();
    assert_eq!(q.accounts.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Only One"]);
    assert!(r.ok());
}

#[test]
fn accounts_with_reconcile_information_are_counted_and_binary_columns_do_not_stop_the_read() {
    let (q, r) = changed(
        "reconcile",
        "UPDATE ZACCOUNT SET ZRECONCILEINFO = x'62706c697374' WHERE Z_PK IN (1, 2);
        UPDATE Z_METADATA SET Z_PLIST = x'00010203'",
    );
    assert_eq!(r.seen.reconcile_info, 2);
    assert!(r.text().contains("accounts with reconcile info (not read yet): 2"));
    assert_eq!(q.accounts.len(), 6);
}

#[test]
fn only_the_first_twenty_details_of_a_failed_check_are_shown() {
    let report = Report {
        balances: vec![],
        checks: vec![Check {
            name: "Every transfer has its other side".into(),
            ok: false,
            detail: (1..=25).map(|i| format!("row {i}")).collect(),
        }],
        seen: Seen::default(),
    };
    let text = report.text();
    assert!(text.contains("row 20\n") && !text.contains("row 21"));
    assert!(text.contains("…and 5 more"));
    assert!(!report.ok());
}

#[test]
fn a_value_stored_in_the_file_reads_the_way_its_column_is_meant() {
    use qmac_reader::staging::{Entity, Row, Staging, Table, V};
    use std::collections::{BTreeMap, HashMap};
    assert_eq!(V::Real(7.0).int(), Some(7));
    assert_eq!(V::Real(7.5).int(), None);
    assert_eq!(V::Text(" 12 ".into()).int(), Some(12));
    assert_eq!(V::Int(3).real(), Some(3.0));
    assert_eq!(V::Real(2.5).real(), Some(2.5));
    assert_eq!(V::Null.real(), None);
    assert_eq!(V::Text("2.5".into()).real(), Some(2.5));
    assert_eq!(V::Blob(vec![1]).int(), None);
    assert_eq!(serde_json::to_string(&V::Blob(vec![0x0a, 0xff])).unwrap(), "\"0aff\"");

    let table = Table {
        columns: vec!["Z_PK".into(), "N".into(), "B".into()],
        rows: vec![vec![V::Int(5), V::Int(42), V::Blob(vec![1])]],
        pks: HashMap::from([(5, 0)]),
    };
    let row = Row { table: &table, i: 0 };
    assert_eq!(row.text("N"), "42");
    assert_eq!(row.text("B"), "", "a binary column is not text");
    assert_eq!(row.text("MISSING"), "");

    let st = Staging {
        entities: BTreeMap::from([(1, Entity { name: "A".into(), sup: 0 }), (2, Entity { name: "B".into(), sup: 1 })]),
        tables: BTreeMap::new(),
    };
    assert!(st.is_a(2, "A") && st.is_a(2, "B"));
    assert!(!st.is_a(1, "B"), "a parent is not its child");
    assert!(!st.is_a(99, "A"), "an entity number the file doesn't list");
}

#[test]
fn an_entity_that_is_its_own_parent_does_not_loop_forever() {
    use qmac_reader::staging::{Entity, Staging};
    let st = Staging {
        entities: std::collections::BTreeMap::from([(1, Entity { name: "A".into(), sup: 1 })]),
        tables: Default::default(),
    };
    assert!(!st.is_a(1, "Z"));
}

#[test]
fn a_transfer_whose_other_side_was_deleted_is_unpaired_and_listed() {
    for (name, sql) in [
        ("deleted-side", "UPDATE ZTRANSACTION SET ZDELETIONCOUNT = 1 WHERE Z_PK = 116"),
        ("deleted-entry", "UPDATE ZCASHFLOWTRANSACTIONENTRY SET ZDELETIONCOUNT = 1 WHERE ZPARENT = 116"),
    ] {
        let (q, r) = changed(name, sql);
        let t = txn(&q, "Everyday Checking", -50_000);
        assert_eq!((t.lines[0].transfer, t.pair), (None, None), "{name}: no link to a side that is gone");
        assert_eq!(
            check(&r, "Every transfer has its other side").detail,
            ["Everyday Checking, 2026-12-05, -500.00"],
            "{name}"
        );
    }
}

#[test]
fn a_transfer_naming_a_side_in_its_own_account_is_not_a_transfer() {
    let (q, r) =
        changed("self-transfer", "UPDATE ZCASHFLOWTRANSACTIONENTRY SET ZTRANSFER = '2001' WHERE ZPARENT = 111");
    let t = txn(&q, "Everyday Checking", -9618);
    assert_eq!((t.lines[0].transfer, t.pair, t.lines[0].cat.as_str()), (None, None, "Groceries"));
    assert_eq!(check(&r, "Every transfer has its other side").detail, ["Everyday Checking, 2026-12-04, -96.18"]);
}

#[test]
fn transfers_known_only_by_account_pair_one_to_one_nearest_date_first() {
    let row = |pk: i64, acct: i64, date: &str, amt: &str, to: i64| {
        format!("INSERT INTO ZTRANSACTION (Z_PK, Z_ENT, ZACCOUNT, \
        ZENTEREDDATE, ZAMOUNT, ZTARGETACCOUNT, ZDELETIONCOUNT, ZGUID) VALUES ({pk}, 51, {acct}, {}, '{amt}', {to}, 0, 'txn-{pk}');",
        fixture::at(date))
    };
    let sql = [
        row(140, 1, "2026-12-20", "-450", 3),
        row(141, 3, "2026-12-21", "450", 1),
        row(142, 1, "2026-12-27", "-450", 3),
    ]
    .concat();
    let (q, r) = changed("pairs", &sql);
    let ck = &q.accounts.iter().find(|a| a.name == "Everyday Checking").unwrap().txns;
    let pair = |pk: i64| ck.iter().find(|t| t.pk == pk).unwrap().pair;
    assert_eq!((pair(117), pair(140), pair(142)), (Some((3, 118)), Some((3, 141)), Some((3, 0))));
    let visa = &q.accounts.iter().find(|a| a.name == "Rewards Visa").unwrap().txns;
    assert_eq!(visa.iter().find(|t| t.pk == 141).unwrap().pair, Some((1, 140)), "both sides name each other");
    assert_eq!(check(&r, "Every transfer has its other side").detail, ["Everyday Checking, 2026-12-27, -450.00"]);
}

#[test]
fn a_transaction_with_no_date_is_left_undated_for_the_import_to_report() {
    let (q, r) = changed("nodate", "UPDATE ZTRANSACTION SET ZENTEREDDATE = NULL, ZPOSTEDDATE = NULL WHERE Z_PK = 111");
    assert_eq!(txn(&q, "Everyday Checking", -9618).date, "");
    assert_eq!(r.seen.times.values().sum::<usize>(), q.accounts.iter().map(|a| a.txns.len()).sum::<usize>() - 1);
}

#[test]
fn a_two_line_split_that_does_not_add_up_is_named() {
    let (_, r) = changed(
        "splitsum2",
        "UPDATE ZCASHFLOWTRANSACTIONENTRY SET ZAMOUNT = '-60' WHERE ZPARENT = 125 AND ZSEQUENCENUMBER = 0",
    );
    assert_eq!(
        check(&r, "Split lines add up to their transaction").detail,
        ["Everyday Checking, 2026-12-10 Credit Union: lines add up to -410.00, amount -400.00"]
    );
}

#[test]
fn accounts_and_bills_keep_quickens_ids_and_odd_rules_are_reported() {
    let (q, r) = changed("ids", "UPDATE ZSCHEDULEENTRY SET ZPATTERN = 'FREQ=MONTHLY;BYDAY=2TU' WHERE Z_PK = 1");
    assert_eq!(q.accounts.iter().find(|a| a.name == "House").unwrap().guid, "acct-4");
    let water = q.schedules.iter().find(|s| s.pk == 130).unwrap();
    assert_eq!((water.guid.as_str(), water.repeat.as_deref(), water.rough), ("txn-130", Some("monthly"), true));
    assert_eq!(
        check(&r, "Every repeating bill's rule is one the app follows").detail,
        ["FREQ=MONTHLY;BYDAY=2TU", "FREQ=DAILY;INTERVAL=1"]
    );
}
