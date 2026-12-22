use super::*;
use crate::model::Clr;
use crate::testkit::{go, sample, with};

const QFX: &str = include_str!("../../../../ui/checks/fixtures/acme-checking.qfx");

fn choose(s: &mut Session, name: &str, text: &str) {
    go(s, Intent::FileChosen { name: name.into(), text: text.into(), more: false });
}

fn title(s: &Session) -> String {
    let Some(Form { kind: FormKind::Import(k), .. }) = &s.ui.form else { return String::new() };
    match k {
        ImportForm::Help => "help".into(),
        ImportForm::Error { title, .. } => title.clone(),
        ImportForm::Account { .. } => "account".into(),
        ImportForm::Summary { acct, items, .. } => format!("{acct}: {}", items.join(" | ")),
        ImportForm::Quicken { items, .. } => format!("quicken: {}", items.join(" | ")),
    }
}

#[test]
fn qfx_odd_dates_are_counted_not_fatal() {
    for d in ["2026120é", "é2026120", "2026-12-01", "20261", "20261340", "", "２０２６１２０１"] {
        let text = QFX.replacen("<DTPOSTED>", &format!("<DTPOSTED>{d}<X>"), 1);
        let p = parse_qfx(&text);
        assert_eq!((p.rows.len(), p.bad), (12, 1), "{d}");
    }
    let mut s = sample();
    choose(&mut s, "odd.qfx", &QFX.replacen("<DTPOSTED>", "<DTPOSTED>2026120é", 1));
    assert!(crate::testkit::text(&title(&s)).contains("1 line in the file couldn’t be read"), "{}", title(&s));
}

#[test]
fn qfx_parses() {
    let p = parse_qfx(QFX);
    assert_eq!(p.acct_no, "4821");
    assert_eq!(p.rows.len(), 13);
    assert_eq!(p.ty, Some("checking"));
}

#[test]
fn csv_balance_is_the_newest_rows_either_way() {
    for t in [
        "Date,Description,Amount,Running Bal.\n12/09/2026,B,-10.00,90.00\n12/01/2026,A,-5.00,100.00\n",
        "Date,Description,Amount,Running Bal.\n12/01/2026,A,-5.00,100.00\n12/09/2026,B,-10.00,90.00\n",
    ] {
        assert_eq!(parse_csv(t, "2026-12-10").unwrap().ledger, Some(9000));
    }
}

#[test]
fn payees_are_cleaned() {
    let s = sample();
    assert_eq!(clean_payee(&s, "WALGREENS #1234 SPRINGFIELD IL"), "Walgreens");
    assert_eq!(clean_payee(&s, "SHELL OIL 57444  SPRINGFIELD"), "Shell Oil");
    assert_eq!(clean_payee(&s, "B&H PHOTO"), "B&H Photo");
}

#[test]
fn import_matches_and_is_not_doubled() {
    let mut s = sample();
    go(&mut s, Intent::OpenAccount { id: "chk".into() });
    let before = s.cur().unwrap().txns.len();
    choose(&mut s, "acme-checking.qfx", QFX);
    let t = crate::testkit::text(&title(&s));
    assert!(t.starts_with("Acme Checking: 3 new transactions"), "{t}");
    assert!(t.contains("10 matched ones") && t.contains("Paid the City Water bill"), "{t}");
    assert_eq!(s.cur().unwrap().txns.len(), before + 3);
    go(&mut s, Intent::FormCancel);
    choose(&mut s, "acme-checking.qfx", QFX);
    assert_eq!(title(&s), "Nothing new in this file");
    assert_eq!(s.cur().unwrap().txns.len(), before + 3);
}

#[test]
fn unknown_number_asks_and_new_account_is_made() {
    let mut s = sample();
    let text = "<OFX><BANKACCTFROM><ACCTID>99990001<ACCTTYPE>SAVINGS</BANKACCTFROM><STMTTRN><DTPOSTED>20261201<TRNAMT>-5.00<FITID>x1<NAME>FEE</STMTTRN></OFX>";
    choose(&mut s, "new.qfx", text);
    assert_eq!(title(&s), "account");
    assert_eq!(s.ui.form.as_ref().unwrap().val("name"), "Savings ending 0001");
    with(&mut s, Intent::FormSubmit, &[("form.acct", "new"), ("form.name", "Savings ending 0001")]);
    assert!(title(&s).starts_with("Savings ending 0001: <b>1</b> new transaction,"), "{}", title(&s));
    let a = s.book.acct_by_name("Savings ending 0001").unwrap();
    assert_eq!((a.acct_no.as_deref(), a.txns.len(), a.sub.as_deref()), (Some("0001"), 1, Some("savings")));
    go(&mut s, Intent::Undo);
    assert!(s.ui.form.is_none() && s.book.acct_by_name("Savings ending 0001").is_none());
}

#[test]
fn plain_words_when_wrong() {
    let mut s = sample();
    choose(&mut s, "x.pdf", "%PDF-1.4");
    assert_eq!(title(&s), "Can’t import this file");
    choose(&mut s, "x.csv", "Dear customer,\nhello");
    assert_eq!(title(&s), "Can’t read this spreadsheet");
    go(&mut s, Intent::FileChosen { name: "a".into(), text: "".into(), more: true });
    assert_eq!(title(&s), "One file at a time");
}

#[test]
fn csv_quotes_blank_lines_and_the_beginning_balance_row_are_read_as_a_bank_means_them() {
    let t = "Date,Description,Amount,Running Bal.\n\n12/01/2026,Beginning balance as of 12/01/2026,,100.00\n\
            12/02/2026,\"JOE'S \"\"BEST\"\" PIZZA, MAIN ST\",-5.00,95.00\n";
    let p = parse_csv(t, "2026-12-10").unwrap();
    assert_eq!(p.rows.len(), 1);
    assert_eq!((p.rows[0].text.as_str(), p.rows[0].amt), ("JOE'S \"BEST\" PIZZA, MAIN ST", -500));
}

#[test]
fn a_store_number_after_a_spaced_hash_is_cut_from_the_payee() {
    let s = sample();
    assert_eq!(clean_payee(&s, "ACE HARDWARE #  0457 SPRINGFIELD"), "Ace Hardware");
}

#[test]
fn a_download_that_pays_a_one_time_bill_takes_its_payee_and_category_and_ends_it() {
    let mut s = sample();
    let rid = s.book.next_id();
    s.book.reminders.push(crate::model::Reminder {
        anchor: None,
        qid: None,
        id: rid,
        payee: "Dr. Okafor".into(),
        amt: -12000,
        acct: "chk".into(),
        cat: "Medical".into(),
        repeat: "once".into(),
        next: "2026-12-08".into(),
        split: None,
        extra: Default::default(),
    });
    let p = Parsed {
        acct_no: String::new(),
        ty: None,
        ledger: None,
        bad: 0,
        rows: vec![Row {
            date: "2026-12-09".into(),
            amt: -12000,
            text: "DR OKAFOR CLINIC".into(),
            num: String::new(),
            fitid: "X1".into(),
        }],
    };
    let res = merge_rows(&mut s, "chk", &p);
    assert_eq!(res.bills, [("Dr. Okafor".to_string(), None)]);
    assert!(s.book.reminders.iter().all(|r| r.id != rid));
    let t = s.book.acct("chk").unwrap().txns.iter().find(|t| t.fitid.as_deref() == Some("X1")).unwrap();
    assert_eq!((t.payee.as_str(), t.cat.as_str()), ("Dr. Okafor", "Medical"));
}

#[test]
fn a_file_dropped_while_editing_waits_and_unreadable_rows_are_named() {
    let mut s = sample();
    go(&mut s, Intent::Edit { id: None });
    choose(&mut s, "acme-checking.qfx", QFX);
    assert!(s.ui.msg.as_ref().unwrap().text.ends_with("Then drop the file again."));
    assert_eq!(title(&s), "");
    go(&mut s, Intent::CancelEdit);
    choose(&mut s, "bank.csv", "Date,Description,Amount\nyesterday,Coffee,-3.00\n");
    assert_eq!(title(&s), "No transactions in this file");
    let Some(Form { kind: FormKind::Import(ImportForm::Error { text, .. }), .. }) = &s.ui.form else { panic!() };
    assert!(text.starts_with("None of the transactions in “bank.csv” could be read."), "{text}");
}

#[test]
fn the_summary_counts_what_has_no_category() {
    let mut s = sample();
    go(&mut s, Intent::OpenAccount { id: "chk".into() });
    choose(
        &mut s,
        "bank.csv",
        "Date,Description,Amount\n12/09/2026,ZQXV UNKNOWN 1,-3.00\n12/09/2026,QQQZ UNKNOWN 2,-4.00\n",
    );
    assert_eq!(title(&s), "account", "a spreadsheet has no account number, so it asks which account");
    with(&mut s, Intent::FormSubmit, &[("form.acct", "chk")]);
    let t = title(&s);
    assert!(t.contains("2 have no category yet."), "{t}");
    go(&mut s, Intent::Undo);
    choose(&mut s, "bank.csv", "Date,Description,Amount\n12/09/2026,ZQXV UNKNOWN 1,-3.00\n");
    with(&mut s, Intent::FormSubmit, &[("form.acct", "chk")]);
    assert!(title(&s).contains("One has no category yet."), "{}", title(&s));
}

fn row(date: &str, amt: i64, text: &str, fitid: &str) -> Row {
    Row { date: date.into(), amt, text: text.into(), num: String::new(), fitid: fitid.into() }
}

fn parsed(rows: Vec<Row>) -> Parsed {
    Parsed { acct_no: String::new(), ty: None, ledger: None, bad: 0, rows }
}

fn hand(s: &mut Session, date: &str, amt: i64, num: &str, payee: &str) -> i64 {
    let id = s.book.next_id();
    let t = Txn {
        qid: None,
        id,
        date: date.into(),
        num: num.into(),
        payee: payee.into(),
        cat: String::new(),
        amt,
        clr: Clr::No,
        hand: true,
        link: None,
        memo: String::new(),
        split: None,
        unrev: None,
        dl: None,
        bank: None,
        fitid: None,
        extra: Default::default(),
    };
    s.book.accounts.iter_mut().find(|a| a.id == "chk").unwrap().txns.push(t);
    id
}

fn txn(s: &Session, id: i64) -> &Txn {
    s.book.acct("chk").unwrap().txn(id).unwrap()
}

fn merge(s: &mut Session, rows: Vec<Row>) -> Merged {
    merge_rows(s, "chk", &parsed(rows))
}

#[test]
fn a_matched_hand_entry_is_marked_matched_and_cleared_but_a_reconciled_one_stays() {
    let mut s = sample();
    let (a, b) = (hand(&mut s, "2026-12-05", -7777, "", "Mine"), hand(&mut s, "2026-12-05", -7778, "", "Mine"));
    s.book.accounts.iter_mut().find(|a| a.id == "chk").unwrap().txns.iter_mut().find(|t| t.id == b).unwrap().clr =
        Clr::Reconciled;
    let res =
        merge(&mut s, vec![row("2026-12-06", -7777, "BANK WORDS", "m1"), row("2026-12-06", -7778, "BANK B", "m2")]);
    assert_eq!((res.matched, res.added.len()), (2, 0));
    let t = txn(&s, a);
    assert_eq!(
        (t.unrev.as_deref(), t.clr, t.fitid.as_deref(), t.bank.as_deref(), t.payee.as_str()),
        (Some("matched"), Clr::Cleared, Some("m1"), Some("BANK WORDS"), "Mine")
    );
    assert_eq!(txn(&s, b).clr, Clr::Reconciled);
}

#[test]
fn a_hand_entry_matches_from_3_days_before_to_7_after() {
    for (date, hit) in [("2026-12-02", true), ("2026-12-01", false), ("2026-12-12", true), ("2026-12-13", false)] {
        let mut s = sample();
        hand(&mut s, "2026-12-05", -7777, "", "Mine");
        let res = merge(&mut s, vec![row(date, -7777, "X", "w1")]);
        assert_eq!(res.matched == 1, hit, "{date}");
        assert_eq!(res.added.len(), usize::from(!hit), "{date}");
    }
}

#[test]
fn the_same_check_number_matches_within_90_days_only() {
    for (date, hit) in [("2027-03-05", true), ("2027-03-06", false), ("2026-09-06", true), ("2026-09-05", false)] {
        let mut s = sample();
        hand(&mut s, "2026-12-05", -7777, "1234", "Mine");
        let mut r = row(date, -7777, "CHECK", "c1");
        r.num = "1234".into();
        assert_eq!(merge(&mut s, vec![r]).matched == 1, hit, "{date}");
    }
    let mut s = sample();
    hand(&mut s, "2026-12-05", -7777, "1234", "Mine");
    let mut r = row("2027-01-05", -7777, "CHECK", "c1");
    r.num = "9999".into();
    assert_eq!(merge(&mut s, vec![r]).matched, 0, "another check number gets only the short window");
}

#[test]
fn the_nearest_hand_entry_wins_whichever_comes_first() {
    for far_first in [true, false] {
        let mut s = sample();
        let (far, near);
        if far_first {
            far = hand(&mut s, "2026-12-03", -7777, "", "Far");
            near = hand(&mut s, "2026-12-08", -7777, "", "Near");
        } else {
            near = hand(&mut s, "2026-12-08", -7777, "", "Near");
            far = hand(&mut s, "2026-12-03", -7777, "", "Far");
        }
        merge(&mut s, vec![row("2026-12-09", -7777, "X", "n1")]);
        assert_eq!((txn(&s, near).fitid.is_some(), txn(&s, far).fitid.is_some()), (true, false), "{far_first}");
    }
}

#[test]
fn an_entry_that_was_already_downloaded_is_never_matched_again() {
    let mut s = sample();
    merge(&mut s, vec![row("2026-12-05", -7777, "FIRST WORDS", "d1")]);
    let res = merge(&mut s, vec![row("2026-12-05", -7777, "OTHER WORDS", "d2")]);
    assert_eq!((res.matched, res.added.len(), res.dup), (0, 1, 0));
}

#[test]
fn a_file_downloaded_again_with_new_ids_adds_nothing_but_twins_in_one_file_both_come_in() {
    let mut s = sample();
    let two = |a: &str, b: &str| vec![row("2026-12-05", -450, "COFFEE", a), row("2026-12-05", -450, "COFFEE", b)];
    let res = merge(&mut s, two("a1", "a2"));
    assert_eq!((res.added.len(), res.dup), (2, 0));
    let res = merge(&mut s, two("b1", "b2"));
    assert_eq!((res.added.len(), res.dup), (0, 2));
    let res = merge(
        &mut s,
        vec![
            row("2026-12-05", -450, "COFFEE", "c1"),
            row("2026-12-05", -450, "COFFEE", "c2"),
            row("2026-12-05", -450, "COFFEE", "c3"),
        ],
    );
    assert_eq!((res.added.len(), res.dup), (1, 2), "a third one is new");
    let res =
        merge(&mut s, vec![row("2026-12-05", -450, "COFFEE ELSEWHERE", "e1"), row("2026-12-06", -450, "COFFEE", "e2")]);
    assert_eq!((res.added.len(), res.dup), (2, 0), "other wording or another day is new");
}

#[test]
fn a_spreadsheet_with_two_identical_rows_brings_in_both_once() {
    let csv = "Date,Description,Amount\n12/09/2026,STARBUCKS,-4.50\n12/09/2026,STARBUCKS,-4.50\n";
    let p = parse_csv(csv, "2026-12-10").unwrap();
    assert_ne!(p.rows[0].fitid, p.rows[1].fitid);
    let mut s = sample();
    assert_eq!(merge_rows(&mut s, "chk", &p).added.len(), 2);
    let again = merge_rows(&mut s, "chk", &p);
    assert_eq!((again.added.len(), again.dup), (0, 2));
}

#[test]
fn a_download_dated_up_to_the_balance_day_is_already_in_the_opening_balance() {
    for (date, absorbed) in [("2026-12-04", true), ("2026-12-05", true), ("2026-12-06", false)] {
        let mut s = sample();
        let a = s.book.accounts.iter_mut().find(|a| a.id == "chk").unwrap();
        a.extra.insert("balDate".into(), "2026-12-05".into());
        let before = a.opening;
        merge(&mut s, vec![row(date, -7777, "X", "o1")]);
        let shift = s.book.acct("chk").unwrap().opening - before;
        assert_eq!(shift, if absorbed { 7777 } else { 0 }, "{date}");
    }
}

fn bill(s: &mut Session, payee: &str) {
    let rid = s.book.next_id();
    s.book.reminders.push(crate::model::Reminder {
        anchor: None,
        qid: None,
        id: rid,
        payee: payee.into(),
        amt: -5000,
        acct: "chk".into(),
        cat: "Fun".into(),
        repeat: "monthly".into(),
        next: "2026-12-20".into(),
        split: None,
        extra: Default::default(),
    });
}

#[test]
fn a_download_pays_a_bill_due_within_10_days_either_side() {
    for (date, pays) in [("2026-12-30", true), ("2026-12-31", false), ("2026-12-10", true), ("2026-12-09", false)] {
        let mut s = sample();
        bill(&mut s, "Gym");
        let res = merge(&mut s, vec![row(date, -5000, "GYM MEMBERSHIP", "g1")]);
        assert_eq!(res.bills.len(), usize::from(pays), "{date}");
    }
}

#[test]
fn a_download_paying_a_transfer_bill_makes_the_other_leg() {
    let mut s = sample();
    bill(&mut s, "Gym");
    s.book.reminders.last_mut().unwrap().cat = "Transfer: Acme Savings".into();
    let legs = |s: &Session| s.book.acct_by_name("Acme Savings").unwrap().txns.len();
    let before = legs(&s);
    let res = merge(&mut s, vec![row("2026-12-20", -5000, "GYM MEMBERSHIP", "g1")]);
    assert_eq!(res.bills.len(), 1);
    assert_eq!(legs(&s), before + 1);
    let t = txn(&s, res.added[0]);
    let leg = s.book.find_linked(t.link.as_deref(), t.id).map(|(a, i)| s.book.accounts[a].txns[i].amt);
    assert_eq!(leg, Some(5000));
}

#[test]
fn a_download_paying_a_bill_into_a_closed_account_leaves_the_category_empty() {
    let mut s = sample();
    bill(&mut s, "Gym");
    s.book.reminders.last_mut().unwrap().cat = "Transfer: Credit Union Checking".into();
    let before = s.book.acct("cu").unwrap().txns.clone();
    let res = merge(&mut s, vec![row("2026-12-20", -5000, "GYM MEMBERSHIP", "g1")]);
    assert_eq!(res.bills.len(), 1, "the bill is still paid");
    assert_eq!(txn(&s, res.added[0]).cat, "");
    assert_eq!(s.book.acct("cu").unwrap().txns, before);
}

#[test]
fn a_bill_with_no_letters_or_digits_in_its_payee_claims_nothing() {
    let mut s = sample();
    bill(&mut s, "电力公司");
    let res = merge(&mut s, vec![row("2026-12-20", -5000, "AMAZON MKTPLACE", "z9")]);
    assert!(res.bills.is_empty());
    assert_eq!(s.book.reminders.iter().filter(|r| r.payee == "电力公司").count(), 1);
}

#[test]
fn the_category_last_used_is_the_newest_whichever_order_they_were_entered() {
    for newest_first in [true, false] {
        let mut s = sample();
        let mut ids = [hand(&mut s, "2026-11-01", -100, "", "Zed"), hand(&mut s, "2026-12-01", -100, "", "Zed")];
        if newest_first {
            ids.reverse();
        }
        let cats = ["Old", "New"];
        let a = s.book.accounts.iter_mut().find(|a| a.id == "chk").unwrap();
        for (id, c) in ids.iter().zip(if newest_first { ["New", "Old"] } else { cats }) {
            a.txns.iter_mut().find(|t| t.id == *id).unwrap().cat = c.into();
        }
        assert_eq!(last_cat(&s, "Zed"), "New", "{newest_first}");
    }
}

#[test]
fn a_money_market_account_is_savings() {
    let q = |ty: &str| format!("<OFX><BANKACCTFROM><ACCTID>12344821<ACCTTYPE>{ty}</BANKACCTFROM></OFX>");
    assert_eq!(parse_qfx(&q("MONEYMRKT")).ty, Some("savings"));
    assert_eq!(parse_qfx(&q("SAVINGS")).ty, Some("savings"));
    assert_eq!(parse_qfx(&q("CHECKING")).ty, Some("checking"));
}

#[test]
fn qfx_amounts_in_the_ways_banks_write_them() {
    let amt = |a: &str| {
        let p = parse_qfx(&format!("<OFX><STMTTRN><DTPOSTED>20261201<TRNAMT>{a}<FITID>z1<NAME>X</STMTTRN></OFX>"));
        p.rows.first().map(|r| r.amt)
    };
    assert_eq!(amt("+12.00"), Some(1200));
    assert_eq!(amt("-12.000"), Some(-1200));
    assert_eq!(amt("-12.0050"), None);
    assert_eq!(amt("-12.001"), None);
    assert_eq!(amt("-12,50"), Some(-1250));
    assert_eq!(amt("12.5"), Some(1250));
    assert_eq!(amt("-1E2"), None);
}

#[test]
fn a_spreadsheet_amount_with_a_comma_for_the_point_is_not_an_amount() {
    let p = parse_csv("Date,Description,Amount\n12/09/2026,A,\"12,50\"\n12/09/2026,B,\"1,250.00\"\n", "2026-12-10")
        .unwrap();
    assert_eq!((p.rows.len(), p.bad), (1, 1));
    assert_eq!(p.rows[0].amt, 125000);
}

#[test]
fn a_spreadsheets_two_digit_year_is_the_nearest_to_today() {
    let p = parse_csv("Date,Description,Amount\n1/5/99,A,-1.00\n1/5/30,B,-2.00\n", "2026-12-10").unwrap();
    assert_eq!((p.rows[0].date.as_str(), p.rows[1].date.as_str()), ("1999-01-05", "2030-01-05"));
}
