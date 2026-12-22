use qmac_reader::{Kind, Status};

use super::*;
use crate::model::Txn;

fn fixture() -> std::path::PathBuf {
    crate::testkit::quicken_file(&std::thread::current().name().unwrap_or("quicken").replace("::", "-"))
}

#[test]
fn the_fixture_becomes_a_book_that_saves_and_loads() {
    let mut book = Book::default();
    let notes = read_into(&mut book, fixture().to_str().unwrap()).unwrap();
    let acct = |n: &str| book.acct_by_name(n).unwrap();
    assert_eq!(acct("Everyday Checking").balance(), 121_549);
    assert_eq!(acct("Everyday Checking").cleared(), 369_057);
    assert_eq!(acct("Rewards Visa").kind, "card");
    assert_eq!(acct("Rainy Day Savings").sub.as_deref(), Some("savings"));
    assert!(acct("Old Credit Union").closed);
    assert_eq!(acct("Car Loan").balance(), -1_165_000);

    let ck = acct("Everyday Checking");
    let to_savings = ck.txns.iter().find(|t| t.amt == -50_000).unwrap();
    assert_eq!(to_savings.cat, "Transfer: Rainy Day Savings");
    let (oa, ot) = book.find_linked(to_savings.link.as_deref(), to_savings.id).unwrap();
    assert_eq!(
        (book.accounts[oa].name.as_str(), book.accounts[oa].txns[ot].cat.as_str()),
        ("Rainy Day Savings", "Transfer: Everyday Checking")
    );
    let payment = ck.txns.iter().find(|t| t.amt == -45_000).unwrap();
    assert_eq!(book.accounts[book.find_linked(payment.link.as_deref(), payment.id).unwrap().0].name, "Rewards Visa");
    let mortgage = ck.txns.iter().find(|t| t.num == "1043").unwrap();
    assert_eq!(mortgage.cat_text(), "Split (3)");
    let car = ck.txns.iter().find(|t| t.amt == -40_000).unwrap().clone();
    let leg = book.acct_by_name("Car Loan").unwrap().txns.iter().find(|t| t.amt == 35_000).unwrap().clone();
    assert_eq!(car.split.as_ref().unwrap()[1].cat, "Transfer: Car Loan");
    assert_eq!(book.split_of(&leg).map(|(_, t)| t.id), Some(car.id), "the loan's side points back at the split line");
    let mut b2 = book.clone();
    let ai = b2.accounts.iter().position(|a| a.name == "Everyday Checking").unwrap();
    b2.sync_transfer(ai, car.id);
    assert_eq!(
        b2.acct_by_name("Car Loan").unwrap().txns.len(),
        book.acct_by_name("Car Loan").unwrap().txns.len(),
        "saving the split again keeps the one leg"
    );
    assert_eq!(ck.txns.iter().find(|t| t.amt == -9618).unwrap().memo, "weekly shop");

    assert!(book.categories.contains(&"Utilities: Water".to_string()));
    assert_eq!(book.income, ["Income", "Income: Pension"], "Quicken's category type comes in");
    let water = book.reminders.iter().find(|r| r.payee == "City Water").unwrap();
    assert_eq!(
        (water.repeat.as_str(), water.next.as_str(), water.cat.as_str()),
        ("monthly", "2027-01-06", "Utilities: Water")
    );
    assert_eq!(water.anchor, Some(6), "the day Quicken's rule names");
    assert_eq!(book.reminders.iter().find(|r| r.payee == "Corner Café").unwrap().repeat, "once");
    assert!(notes.iter().any(|n| n.contains("Corner Café") && n.contains("only once")), "{notes:?}");

    let saved = book.to_json();
    assert_eq!(Book::from_json(&saved).unwrap(), book);
}

fn quicken() -> Quicken {
    qmac_reader::read(&fixture()).unwrap().0
}

#[test]
fn into_a_book_in_use_new_names_come_in_as_new_accounts() {
    let mut book = Book::from_json(include_str!("../../fixtures/sample-book.json")).unwrap();
    let before: Vec<(String, i64)> = book.accounts.iter().map(|a| (a.name.clone(), a.balance())).collect();
    let n = book.accounts.len();
    let items = add_to_book(&quicken(), &mut book);
    assert!(items[0].starts_with("5 new accounts came in: Everyday Checking"), "{items:?}");
    assert_eq!(book.accounts.len(), n + 5);
    assert!(
        items.contains(&"House: 0 transactions came in.".to_string()),
        "same name and kind: merged, value kept: {items:?}"
    );
    for (name, bal) in before {
        assert_eq!(book.acct_by_name(&name).unwrap().balance(), bal, "{name} is untouched");
    }
    assert_eq!(book.acct_by_name("Everyday Checking").unwrap().balance(), 121_549);
    let ck = book.acct_by_name("Everyday Checking").unwrap();
    let to_savings = ck.txns.iter().find(|t| t.amt == -50_000).unwrap();
    assert!(to_savings.link.as_deref().unwrap().starts_with('Q') && to_savings.link.as_deref().unwrap().contains('.'));
    assert_eq!(
        book.accounts[book.find_linked(to_savings.link.as_deref(), to_savings.id).unwrap().0].name,
        "Rainy Day Savings"
    );
    let ids: BTreeSet<i64> = book.accounts.iter().flat_map(|a| a.txns.iter().map(|t| t.id)).collect();
    assert_eq!(ids.len(), book.accounts.iter().map(|a| a.txns.len()).sum::<usize>(), "every id is new");
    assert!(book.reminders.iter().any(|r| r.payee == "City Water" && book.acct(&r.acct).is_some()));
    assert_eq!(Book::from_json(&book.to_json()).unwrap(), book);
}

#[test]
fn the_same_file_twice_merges_and_doubles_nothing() {
    let mut book = Book::default();
    read_into(&mut book, fixture().to_str().unwrap()).unwrap();
    let ck = book.accounts.iter().position(|a| a.name == "Everyday Checking").unwrap();
    let typed = Txn {
        id: book.next_id(),
        date: "2026-12-12".into(),
        payee: "Typed since".into(),
        amt: -1_000,
        ..book.accounts[ck].txns[0].clone()
    };
    book.accounts[ck].txns.push(Txn { link: None, split: None, cat: "Groceries".into(), ..typed });
    let counts: Vec<usize> = book.accounts.iter().map(|a| a.txns.len()).collect();
    let bills = book.reminders.len();
    let items = add_to_book(&quicken(), &mut book);
    assert_eq!(book.accounts.iter().map(|a| a.txns.len()).collect::<Vec<_>>(), counts, "{items:?}");
    assert_eq!(book.reminders.len(), bills);
    let ck = &book.accounts[ck];
    assert_eq!(ck.balance(), 121_549 - 1_000, "its history once, and the one typed since");
    assert!(
        items.iter().any(|i| i.starts_with("Everyday Checking: 0 transactions came in, 8 were already there.")),
        "{items:?}"
    );
    assert!(!items.iter().any(|i| i.contains("without")), "no transfer lost its other side: {items:?}");
}

/// A book as made before Quicken's IDs were kept, or by hand.
fn without_ids(book: &mut Book) {
    book.accounts.iter_mut().for_each(|a| a.qid = None);
    book.reminders.iter_mut().for_each(|r| r.qid = None);
    book.accounts.iter_mut().flat_map(|a| a.txns.iter_mut()).for_each(|t| t.qid = None);
}

#[test]
fn a_transfer_whose_other_side_is_already_there_joins_it() {
    let mut book = Book::default();
    read_into(&mut book, fixture().to_str().unwrap()).unwrap();
    without_ids(&mut book);
    book.accounts.retain(|a| a.name != "Rainy Day Savings");
    let lone = book.bad_links();
    book.accounts
        .iter_mut()
        .flat_map(|a| &mut a.txns)
        .filter(|t| t.link.as_ref().is_some_and(|l| lone.contains(l)))
        .for_each(|t| t.link = None);
    let mut alone = book.clone();
    let items = add_to_book(&quicken(), &mut book);
    assert!(items[1].starts_with("1 new account came in: Rainy Day Savings"), "{items:?}");
    assert!(!items.iter().any(|i| i.contains("without")), "{items:?}");
    let sav = book.accounts.iter().position(|a| a.name == "Rainy Day Savings").unwrap();
    let leg = book.accounts[sav].txns.iter().find(|t| t.amt == 50_000).unwrap().clone();
    let (oa, ot) = book.find_linked(leg.link.as_deref(), leg.id).expect("joined to the side already there");
    assert_eq!((book.accounts[oa].name.as_str(), book.accounts[oa].txns[ot].amt), ("Everyday Checking", -50_000));
    let n = book.accounts[oa].txns.len();
    book.sync_transfer(sav, leg.id);
    assert_eq!(book.accounts[oa].txns.len(), n, "saving it again makes no second other side");

    // The side already there is no longer a transfer: this one stands alone, and says so.
    let ck = alone.accounts.iter().position(|a| a.name == "Everyday Checking").unwrap();
    let id = alone.accounts[ck].txns.iter().find(|t| t.amt == -50_000).unwrap().id;
    alone.accounts[ck].txns.iter_mut().find(|t| t.id == id).unwrap().cat = "Groceries".into();
    alone.sync_transfer(ck, id);
    let items = add_to_book(&quicken(), &mut alone);
    let leg = alone.acct_by_name("Rainy Day Savings").unwrap().txns.iter().find(|t| t.amt == 50_000).unwrap();
    assert_eq!((leg.cat.as_str(), leg.link.as_deref()), ("Transfer: Everyday Checking", None));
    assert!(
        items.contains(
            &"1 transfer came in without its other side, which was already in your accounts. \
            Check it against Quicken."
                .to_string()
        ),
        "{items:?}"
    );
}

#[test]
fn a_transfer_changed_here_to_a_plain_category_stays_changed() {
    let mut book = Book::default();
    read_into(&mut book, fixture().to_str().unwrap()).unwrap();
    let ck = book.accounts.iter().position(|a| a.name == "Everyday Checking").unwrap();
    let id = book.accounts[ck].txns.iter().find(|t| t.amt == -50_000).unwrap().id;
    book.accounts[ck].txns.iter_mut().find(|t| t.id == id).unwrap().cat = "Groceries".into();
    book.sync_transfer(ck, id);
    let sav = |b: &Book| b.acct_by_name("Rainy Day Savings").unwrap().balance();
    let before = sav(&book);
    let items = add_to_book(&quicken(), &mut book);
    assert_eq!(sav(&book), before, "{items:?}");
    assert!(items.iter().any(|i| i.starts_with("Rainy Day Savings: 0 transactions came in")), "{items:?}");
    assert!(!items.iter().any(|i| i.contains("without")), "{items:?}");
}

#[test]
fn a_one_time_bill_finished_here_stays_finished() {
    let mut book = Book::default();
    read_into(&mut book, fixture().to_str().unwrap()).unwrap();
    let rid = book.reminders.iter().find(|r| r.payee == "Corner Café").unwrap().id;
    assert_eq!(book.skip_reminder(rid), None, "a one-time bill skipped is gone");
    let items = add_to_book(&quicken(), &mut book);
    assert!(!book.reminders.iter().any(|r| r.payee == "Corner Café"), "{items:?}");
    assert!(!items.iter().any(|i| i.contains("Corner Café")), "{items:?}");
}

#[test]
fn a_split_whose_transfer_line_is_already_there_joins_it() {
    let mut book = Book::default();
    read_into(&mut book, fixture().to_str().unwrap()).unwrap();
    without_ids(&mut book);
    let ck = book.accounts.iter().position(|a| a.name == "Everyday Checking").unwrap();
    book.accounts[ck].txns.retain(|t| t.amt != -40_000);
    let items = add_to_book(&quicken(), &mut book);
    let car = book.accounts[ck].txns.iter().find(|t| t.amt == -40_000).expect("the split came in").clone();
    let line = &car.split.as_ref().unwrap()[1];
    assert_eq!(line.cat, "Transfer: Car Loan");
    let leg = book.acct_by_name("Car Loan").unwrap().txns.iter().find(|t| t.amt == 35_000).unwrap().clone();
    assert_eq!(leg.link, line.link, "{items:?}");
    assert_eq!(book.split_of(&leg).map(|(_, t)| t.id), Some(car.id));
    book.sync_transfer(ck, car.id);
    assert_eq!(book.acct_by_name("Car Loan").unwrap().txns.iter().filter(|t| t.amt == 35_000).count(), 1);
}

#[test]
fn an_account_started_by_hand_takes_quickens_history_and_opening() {
    let mut book = Book::default();
    read_into(&mut book, fixture().to_str().unwrap()).unwrap();
    without_ids(&mut book);
    let ck = book.accounts.iter().position(|a| a.name == "Everyday Checking").unwrap();
    let keep = book.accounts[ck].txns.len() - 2;
    let gone: i64 = book.accounts[ck].txns[..keep].iter().map(|t| t.amt).sum();
    book.accounts[ck].txns.drain(..keep);
    book.accounts[ck].opening += gone;
    let was = book.accounts[ck].balance();
    assert_eq!(was, 121_549, "set up with today's balance and the last two transactions");
    let items = add_to_book(&quicken(), &mut book);
    let ck = &book.accounts[ck];
    assert_eq!((ck.balance(), ck.txns.len()), (121_549, keep + 2), "{items:?}");
    assert!(items.iter().any(|i| i.starts_with(&format!("Everyday Checking: {keep} transactions came in, 2 were already there. It now starts from Quicken’s opening balance"))), "{items:?}");
}

#[test]
fn only_older_history_moves_the_opening_balance() {
    let mut book = Book::default();
    read_into(&mut book, fixture().to_str().unwrap()).unwrap();
    without_ids(&mut book);
    let ck = book.accounts.iter().position(|a| a.name == "Everyday Checking").unwrap();
    let last = book.accounts[ck].txns.iter().max_by_key(|t| t.date.clone()).unwrap().id;
    book.accounts[ck].txns.retain(|t| t.id != last);
    book.accounts[ck].opening = 100;
    let items = add_to_book(&quicken(), &mut book);
    assert_eq!(book.accounts[ck].opening, 100, "{items:?}");
    assert!(
        items
            .iter()
            .any(|i| i.starts_with("Everyday Checking: 1 transaction came in, 7 were already there. So its balance")),
        "{items:?}"
    );
}

#[test]
fn what_was_deleted_here_comes_back_and_edits_are_not_doubled() {
    let mut book = Book::default();
    read_into(&mut book, fixture().to_str().unwrap()).unwrap();
    let ix = |b: &Book, n: &str| b.accounts.iter().position(|a| a.name == n).unwrap();
    let ck = ix(&book, "Everyday Checking");
    let to_savings = book.accounts[ck].txns.iter().find(|t| t.amt == -50_000).unwrap().clone();
    let (oa, ot) = book.find_linked(to_savings.link.as_deref(), to_savings.id).unwrap();
    book.accounts[oa].txns.remove(ot);
    book.accounts[ck].txns.retain(|t| t.id != to_savings.id && t.amt != -9618);
    book.accounts.retain(|a| a.name != "Old Credit Union");
    let ck = ix(&book, "Everyday Checking");
    book.accounts[ck].name = "Joint Checking".into();
    let sav = ix(&book, "Rainy Day Savings");
    let moved = book.accounts[ck].txns.iter().position(|t| t.num == "1043").unwrap();
    let moved = book.accounts[ck].txns.remove(moved);
    book.accounts[sav].txns.push(moved);
    let water = book.reminders.iter().position(|r| r.payee == "City Water").unwrap();
    (book.reminders[water].payee, book.reminders[water].amt) = ("Water Dept".into(), -7_000);
    book.reminders.retain(|r| r.payee != "Corner Café");
    let txns: usize = book.accounts.iter().map(|a| a.txns.len()).sum();
    let accounts = book.accounts.len();

    let items = add_to_book(&quicken(), &mut book);
    assert_eq!(book.accounts.len(), accounts + 1, "{items:?}");
    assert!(items.contains(&"1 new account came in: Old Credit Union.".to_string()), "{items:?}");
    let cu = &book.accounts[ix(&book, "Old Credit Union")];
    assert_eq!(book.accounts.iter().map(|a| a.txns.len()).sum::<usize>(), txns + 3 + cu.txns.len(), "{items:?}");
    assert!(
        items.iter().any(|i| i.starts_with("Joint Checking: 2 transactions came in, 6 were already there.")),
        "renamed here, still the same account, and its deleted ones back: {items:?}"
    );
    let ck = ix(&book, "Joint Checking");
    let back = book.accounts[ck].txns.iter().find(|t| t.amt == -50_000).unwrap();
    let (oa, _) = book.find_linked(back.link.as_deref(), back.id).expect("the transfer's two sides back together");
    assert_eq!(book.accounts[oa].name, "Rainy Day Savings");
    assert_eq!(book.accounts.iter().flat_map(|a| &a.txns).filter(|t| t.num == "1043").count(), 1, "moved, not doubled");
    let mut bills: Vec<&str> = book.reminders.iter().map(|r| r.payee.as_str()).collect();
    bills.sort();
    assert_eq!(bills, ["Corner Café", "Water Dept"], "the edited bill kept, the deleted one back");
    assert!(items.contains(&"1 bill came in. See it in Bills.".to_string()), "{items:?}");
}

#[test]
fn an_account_named_apart_the_first_time_is_the_same_account_the_next() {
    let mut book = Book::from_json(include_str!("../../fixtures/sample-book.json")).unwrap();
    let visa = book.accounts.iter().position(|a| a.kind == "card").unwrap();
    book.accounts[visa].name = "Everyday Checking".into();
    add_to_book(&quicken(), &mut book);
    let n = (book.accounts.len(), book.reminders.len());
    let items = add_to_book(&quicken(), &mut book);
    assert_eq!((book.accounts.len(), book.reminders.len()), n, "{items:?}");
    assert!(
        items
            .iter()
            .any(|i| i.starts_with("Everyday Checking (Quicken): 0 transactions came in, 8 were already there.")),
        "{items:?}"
    );
}

#[test]
fn bringing_in_the_same_file_again_changes_nothing_and_offers_no_undo() {
    let path = fixture();
    let mut s = crate::testkit::sample();
    let pick = |s: &mut Session| {
        crate::testkit::go(s, crate::controller::Intent::QuickenChosen { path: Some(path.to_str().unwrap().into()) })
    };
    let shown = |s: &Session| match s.ui.form.as_ref().map(|f| &f.kind) {
        Some(crate::forms::FormKind::Import(ImportForm::Quicken { items, undo, .. })) => (items.clone(), *undo),
        _ => panic!("the import window shows what came in"),
    };
    pick(&mut s);
    let (items, undo) = shown(&s);
    assert!(undo);
    assert!(items.contains(&"2 bills came in. See them in Bills.".to_string()), "{items:?}");
    assert!(items.iter().any(|i| i.contains("Corner Café")), "{items:?}");
    s.ui.form = None;
    let (json, label) = (s.book_json(), s.undo_label().map(str::to_owned));

    pick(&mut s);
    let (items, undo) = shown(&s);
    assert!(!undo, "{items:?}");
    assert_eq!((s.book_json(), s.undo_label().map(str::to_owned)), (json.clone(), label));
    assert!(
        !items.iter().any(|i| i.contains("bill") || i.contains("Corner Café")),
        "told once, not every time: {items:?}"
    );
    crate::testkit::go(&mut s, crate::controller::Intent::Undo);
    assert!(s.ui.form.is_none());
    assert_eq!(s.book_json(), json, "Undo here closes the window and undoes nothing else");
}

#[test]
fn a_name_taken_by_another_kind_of_account_is_kept_apart() {
    let mut book = Book::from_json(include_str!("../../fixtures/sample-book.json")).unwrap();
    let visa = book.accounts.iter().position(|a| a.kind == "card").unwrap();
    book.accounts[visa].name = "Everyday Checking".into();
    let items = add_to_book(&quicken(), &mut book);
    assert!(book.acct_by_name("Everyday Checking (Quicken)").is_some(), "{items:?}");
    let sav = book.acct_by_name("Rainy Day Savings").unwrap();
    assert!(sav.txns.iter().any(|t| t.cat == "Transfer: Everyday Checking (Quicken)"), "transfers follow the new name");
    assert!(items[0].contains("Everyday Checking (Quicken) (named “Everyday Checking” in Quicken)"), "{items:?}");
}

#[test]
fn unreadable_files_say_so_plainly() {
    let mut book = Book::default();
    let e = read_into(&mut book, "/nowhere/Home.quicken2017").unwrap_err();
    assert!(e.contains("no Quicken file there"), "{e}");
    let f = fixture().with_file_name("notes.txt");
    std::fs::write(&f, "hello").unwrap();
    assert!(read_into(&mut book, f.to_str().unwrap()).unwrap_err().contains("password"));
    assert_eq!(book, Book::default(), "nothing changed");
}

fn q_acct(pk: i64, name: &str, kind: Kind, txns: Vec<qmac_reader::Txn>) -> qmac_reader::Account {
    qmac_reader::Account {
        pk,
        guid: String::new(),
        name: name.into(),
        kind,
        type_name: String::new(),
        active: true,
        opening: 0,
        notes: String::new(),
        acct_no: None,
        txns,
    }
}

fn q_txn(pk: i64, date: &str, amt: i64) -> qmac_reader::Txn {
    qmac_reader::Txn {
        pk,
        guid: String::new(),
        date: date.into(),
        num: String::new(),
        payee: "Shop".into(),
        memo: String::new(),
        amt,
        status: Status::Uncleared,
        lines: vec![],
        pair: None,
    }
}

fn q_bill(pk: i64, account: i64, payee: &str, next: &str, rule: &str) -> qmac_reader::Schedule {
    let r = qmac_reader::rrule::read(rule);
    qmac_reader::Schedule {
        pk,
        guid: format!("bill-{pk}"),
        account,
        payee: payee.into(),
        amt: -100,
        lines: vec![],
        next: next.into(),
        repeat: r.repeat,
        rough: r.rough,
        until: r.until,
        counted: r.counted,
        day: r.day,
        rrule: rule.into(),
    }
}

#[test]
fn what_the_reader_found_is_told_in_plain_words() {
    use qmac_reader::map::Seen;
    use qmac_reader::report::Check;
    let one = |n: usize| vec![(String::new(), String::new()); n];
    let r = qmac_reader::Report {
        balances: vec![],
        checks: vec![Check { name: "splits".into(), ok: false, detail: vec!["x".into()] }],
        seen: Seen { unpaired: vec![(String::new(), String::new(), 0); 2], sub_cent: one(1), ..Default::default() },
    };
    assert_eq!(
        notes(&r),
        [
            "1 split transaction whose lines don’t add up to its amount. Check it against Quicken.",
            "2 transfers without its other side in the other account. Check them against Quicken.",
            "1 amount had a part smaller than a cent and was rounded to the nearest cent.",
        ]
    );
    let r = qmac_reader::Report {
        balances: vec![],
        checks: vec![Check { name: "splits".into(), ok: false, detail: vec!["x".into(); 3] }],
        seen: Seen { sub_cent: one(2), ..Default::default() },
    };
    assert_eq!(
        notes(&r),
        [
            "3 split transactions whose lines don’t add up to its amount. Check them against Quicken.",
            "2 amounts had a part smaller than a cent and were rounded to the nearest cent.",
        ]
    );
    let at = |n: usize| (0..n).map(|i| (format!("Checking, 2026-12-0{i}"), "x".to_string())).collect();
    let r = qmac_reader::Report {
        balances: vec![],
        checks: vec![],
        seen: Seen { unreadable: at(1), ..Default::default() },
    };
    assert_eq!(
        notes(&r),
        ["1 amount couldn’t be read and came in as 0.00. Type the right one from Quicken: Checking, 2026-12-00."]
    );
    let r = qmac_reader::Report {
        balances: vec![],
        checks: vec![],
        seen: Seen { unreadable: at(7), ..Default::default() },
    };
    assert_eq!(notes(&r), ["7 amounts couldn’t be read and came in as 0.00. Type the right ones from Quicken: \
            Checking, 2026-12-00; Checking, 2026-12-01; Checking, 2026-12-02; Checking, 2026-12-03; Checking, 2026-12-04; and 2 more."]);
    assert!(why(ReadError::Unreadable("disk I/O error".into()))
        .starts_with("Couldn’t read that file (disk I/O error). Quit Quicken 2017"));
}

#[test]
fn investments_same_names_bad_dates_and_odd_bills_are_noted_not_fatal() {
    let mut to_ira = q_txn(14, "2026-12-02", -700);
    to_ira.lines =
        vec![qmac_reader::Line { cat: String::new(), memo: String::new(), amt: -700, transfer: Some(5), leg: None }];
    let mut fees = q_txn(15, "2026-12-03", -5);
    fees.lines = vec![qmac_reader::Line {
        cat: "Transfer: Fees".into(),
        memo: String::new(),
        amt: -5,
        transfer: None,
        leg: None,
    }];
    let q = Quicken {
        accounts: vec![
            q_acct(
                1,
                "Wallet",
                Kind::Cash,
                vec![q_txn(10, "2026-12-01", -500), q_txn(11, "", -100), q_txn(12, "2026-13-40", -100), to_ira, fees],
            ),
            q_acct(2, "Wallet", Kind::Checking, vec![]),
            q_acct(3, " ", Kind::Savings, vec![]),
            q_acct(4, "Brokerage", Kind::Investment, vec![q_txn(13, "2026-12-01", 100)]),
            q_acct(5, "IRA", Kind::Investment, vec![]),
            q_acct(6, "WALLET", Kind::Cash, vec![]),
        ],
        categories: vec!["Transfer".into(), "Transfer: Fees".into(), "Groceries".into()],
        schedules: vec![
            q_bill(1, 1, "Allowance", "someday", "FREQ=MONTHLY"),
            q_bill(2, 4, "Fee", "2027-01-01", "FREQ=MONTHLY"),
            q_bill(3, 2, "", "2027-01-01", "FREQ=HOURLY"),
            q_bill(4, 1, "Rent", "2027-01-01", "FREQ=MONTHLY;BYMONTHDAY=-1"),
            q_bill(5, 1, "Loan", "2027-01-01", "FREQ=MONTHLY;UNTIL=20270601T000000Z"),
            q_bill(6, 1, "Gym", "2027-01-01", "FREQ=MONTHLY;UNTIL=20261201"),
            q_bill(7, 1, "Lessons", "2027-01-01", "FREQ=WEEKLY;COUNT=10"),
        ],
        ..Default::default()
    };
    let mut book = Book::default();
    let notes = to_book(&q, &mut book);
    let names: Vec<(&str, Option<&str>)> = book.accounts.iter().map(|a| (a.name.as_str(), a.sub.as_deref())).collect();
    assert_eq!(
        names,
        [("Wallet", Some("cash")), ("Wallet (2)", None), ("Account", Some("savings")), ("WALLET (3)", Some("cash"))],
        "names that differ only in case are kept apart too"
    );
    assert_eq!(book.accounts[0].txns.len(), 3);
    assert_eq!(
        book.accounts[0].txns.iter().map(|t| t.cat.as_str()).collect::<Vec<_>>(),
        ["", "", "Transfers (Quicken): Fees"]
    );
    assert_eq!(
        book.categories,
        ["Groceries", "Transfers (Quicken)", "Transfers (Quicken): Fees"],
        "Quicken's own Transfer categories can't pass for transfers to an account"
    );
    let bills: Vec<(&str, &str)> = book.reminders.iter().map(|r| (r.payee.as_str(), r.repeat.as_str())).collect();
    assert_eq!(
        bills,
        [("", "once"), ("Rent", "monthly"), ("Loan", "monthly"), ("Lessons", "weekly")],
        "left out: the bill with no date, the one on an investment account, and the one that has ended"
    );
    assert_eq!(notes, [
            "2 investment accounts didn’t come in, because OpenQuickLedger doesn’t keep investments yet: Brokerage, IRA.",
            "2 transactions with a date that couldn’t be read didn’t come in.",
            "1 transfer to an account that didn’t come in (such as an investment account) came in with no category: \
             Wallet, 12/2/2026. Give it a category in the register.",
            "1 bill with no date didn’t come in.",
            "1 bill repeats on a schedule OpenQuickLedger can’t follow, so it is set to come only once: (no payee). Change it in Bills.",
            "1 bill comes on days OpenQuickLedger follows only roughly (such as the second Tuesday, the last day, or twice a \
             month): Rent. Check its dates in Bills.",
            "1 bill stops on a set date in Quicken, but OpenQuickLedger keeps reminding: Loan (6/1/2027). Delete it in Bills then.",
            "1 bill stops after a set number of times in Quicken, but OpenQuickLedger keeps reminding: Lessons. Delete it in \
             Bills when it is done.",
        ]);
}

#[test]
fn a_file_that_cant_be_read_after_setup_says_why_and_changes_nothing() {
    let mut s = crate::testkit::sample();
    let before = s.book_json();
    crate::testkit::go(
        &mut s,
        crate::controller::Intent::QuickenChosen { path: Some("/nowhere/Home.quicken2017".into()) },
    );
    assert_eq!(s.book_json(), before);
    match s.ui.form.as_ref().map(|f| &f.kind) {
        Some(crate::forms::FormKind::Import(ImportForm::Error { title, text })) => {
            assert_eq!(title, "Couldn’t bring in that file");
            assert!(text.starts_with("There’s no Quicken file there."), "{text}");
        }
        _ => panic!("the import window shows the reason"),
    }
}

#[test]
fn the_same_file_again_brings_in_nothing_even_after_edits_and_keeps_them() {
    let path = fixture();
    let path = path.to_str().unwrap();
    let mut book = Book::default();
    read_into(&mut book, path).unwrap();
    let ck = book.accounts.iter().position(|a| a.name == "Everyday Checking").unwrap();
    let n = book.accounts[ck].txns.len();
    assert!(book.accounts[ck].txns.iter().all(|t| t.qid.is_some()), "each keeps Quicken's ID");
    let shop = book.accounts[ck].txns.iter().position(|t| t.amt == -9618).unwrap();
    let t = &mut book.accounts[ck].txns[shop];
    (t.date, t.payee, t.amt) = ("2026-12-05".into(), "Corner Grocer".into(), -9700);
    let before = book.to_json();

    let mut again = book.clone();
    let (q, _) = read(path).unwrap();
    let items = add_to_book(&q, &mut again);
    assert!(items.iter().any(|i| i.starts_with("Everyday Checking: 0 transactions came in")), "{items:?}");
    assert_eq!(again.accounts[ck].txns.len(), n);
    again.seq = book.seq;
    assert_eq!(again.to_json(), before, "nothing in the book changes");

    // A book made before transactions kept Quicken's ID: matched by date and amount, which gives them the ID,
    // so the next time an edited date doesn't double them either.
    let mut old = Book::default();
    read_into(&mut old, path).unwrap();
    without_ids(&mut old);
    add_to_book(&q, &mut old);
    let t = old.accounts[ck].txns.iter_mut().find(|t| t.amt == -9618).unwrap();
    assert!(t.qid.is_some());
    t.date = "2026-12-05".into();
    add_to_book(&q, &mut old);
    assert_eq!(old.accounts[ck].txns.len(), n);
}

#[test]
fn an_amount_quicken_stored_wrongly_comes_in_as_nothing_and_says_where() {
    let b = fixture();
    rusqlite::Connection::open(b.join("data"))
        .unwrap()
        .execute_batch(
            "UPDATE ZTRANSACTION SET ZAMOUNT = x'00ff' WHERE Z_PK = 113;
             UPDATE ZACCOUNT SET ZNAME = 'Bills & More' WHERE ZNAME = 'Everyday Checking';",
        )
        .unwrap();
    let path = b.to_str().unwrap();

    let notes = read_into(&mut Book::default(), path).unwrap();
    let note = notes.iter().find(|n| n.contains("couldn’t be read")).expect("setup lists it");
    assert!(
        note.starts_with(
            "1 amount couldn’t be read and came in as 0.00. Type the right one from Quicken: Bills & More, 2026-"
        ),
        "{note}"
    );

    let mut s = crate::testkit::sample();
    crate::testkit::go(&mut s, crate::controller::Intent::QuickenChosen { path: Some(path.into()) });
    match s.ui.form.as_ref().map(|f| &f.kind) {
        Some(crate::forms::FormKind::Import(ImportForm::Quicken { items, .. })) => assert!(
            items.iter().any(|i| i.contains("came in as 0.00") && i.contains("Bills & More, 2026-")),
            "{items:?}"
        ),
        _ => panic!("the import window shows what came in"),
    }
}

#[test]
fn without_ids_only_the_same_day_payee_and_amount_is_the_same_and_the_window_says_so() {
    let mut book = Book::default();
    read_into(&mut book, fixture().to_str().unwrap()).unwrap();
    without_ids(&mut book);
    let ck = book.accounts.iter().position(|a| a.name == "Everyday Checking").unwrap();
    let n = book.accounts[ck].txns.len();
    let shop = book.accounts[ck].txns.iter_mut().find(|t| t.amt == -9618).unwrap();
    shop.date = crate::format::add_days(&shop.date, 3);
    let payee = shop.payee.clone();
    let other = book.accounts[ck].txns.iter_mut().find(|t| t.amt == -12_847).unwrap();
    other.payee = "Renamed here".into();
    let items = add_to_book(&quicken(), &mut book);
    assert_eq!(book.accounts[ck].txns.len(), n + 2, "a moved date or another payee comes in again: {items:?}");
    assert_eq!(book.bad_links(), Vec::<String>::new());
    assert!(
        items[0].starts_with(
            "Some transactions here weren’t brought in from Quicken, so they were matched by date, payee and amount."
        ),
        "{items:?}"
    );
    let twice = items.iter().find(|i| i.starts_with("2 transactions may now show twice")).expect("{items:?}");
    assert!(twice.contains(&payee) && twice.contains("Everyday Checking"), "{twice}");
}

#[test]
fn with_ids_on_both_sides_the_window_says_nothing_of_matching() {
    let mut book = Book::default();
    read_into(&mut book, fixture().to_str().unwrap()).unwrap();
    let items = add_to_book(&quicken(), &mut book);
    assert!(!items.iter().any(|i| i.contains("weren’t brought in") || i.contains("twice")), "{items:?}");
}
