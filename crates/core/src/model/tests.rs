use super::*;

#[test]
fn a_cleared_mark_is_saved_as_before_and_an_odd_one_reads_as_not_cleared() {
    for (c, saved) in [(Clr::No, "\"\""), (Clr::Cleared, "\"c\""), (Clr::Reconciled, "\"R\"")] {
        assert_eq!(serde_json::to_string(&c).unwrap(), saved);
        assert_eq!(serde_json::from_str::<Clr>(saved).unwrap(), c);
    }
    assert_eq!(serde_json::from_str::<Clr>("\"x\"").unwrap(), Clr::No);
}

pub fn sample() -> Book {
    Book::from_json(include_str!("../../fixtures/sample-book.json")).unwrap()
}

#[test]
fn sample_round_trips_whole() {
    let text = include_str!("../../fixtures/sample-book.json");
    let a: Value = serde_json::from_str(text).unwrap();
    let b: Value = serde_json::from_str(&sample().to_json()).unwrap();
    assert_eq!(a, b);
}

#[test]
fn fields_from_a_newer_version_survive_a_save() {
    let mut v: Value = serde_json::from_str(&sample().to_json()).unwrap();
    v["futureKey"] = 7.into();
    v["groups"][0]["color"] = "teal".into();
    v["accounts"][0]["futureAcct"] = true.into();
    v["accounts"][0]["txns"][0]["futureTxn"] = 1.into();
    v["security"]["futureSec"] = "x".into();
    v["reminders"][0]["futureRem"] = 2.into();
    let split = v["accounts"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .flat_map(|a| a["txns"].as_array_mut().unwrap().iter_mut())
        .find(|t| t["split"].is_array())
        .expect("the sample has a split");
    split["split"][0]["futureLine"] = 3.into();
    let back: Value = serde_json::from_str(&Book::from_json(&v.to_string()).unwrap().to_json()).unwrap();
    assert_eq!(back, v);
}

#[test]
fn a_link_joins_two_transactions_or_a_split_line_and_its_leg() {
    let mut b = sample();
    assert_eq!(b.bad_links(), Vec::<String>::new());
    let (ai, t) = b
        .accounts
        .iter()
        .enumerate()
        .find_map(|(i, a)| a.txns.iter().find(|t| t.link.is_some()).map(|t| (i, t.clone())))
        .unwrap();
    b.accounts[ai].txns.retain(|x| x.id != t.id);
    assert_eq!(b.bad_links(), vec![t.link.unwrap()], "its leg is left alone");
}

#[test]
fn a_book_from_an_older_build_sheds_quicken_seen() {
    let mut v: Value = serde_json::from_str(&sample().to_json()).unwrap();
    v["quickenSeen"] = serde_json::json!(["Q-1"]);
    let back: Value = serde_json::from_str(&Book::from_json(&v.to_string()).unwrap().to_json()).unwrap();
    assert_eq!(back.get("quickenSeen"), None);
}

#[test]
fn bad_dates_and_unnegatable_amounts_are_damaged() {
    let good: Value = serde_json::from_str(&sample().to_json()).unwrap();
    type Break = (&'static str, fn(&mut Value));
    let breaks: [Break; 8] = [
        ("short date", |v| v["accounts"][0]["txns"][0]["date"] = "20".into()),
        ("not a real day", |v| v["accounts"][0]["txns"][0]["date"] = "2026-02-30".into()),
        ("multibyte date", |v| v["accounts"][0]["txns"][0]["date"] = "2026-1é-01".into()),
        ("i64::MIN amount", |v| v["accounts"][0]["txns"][0]["amt"] = i64::MIN.into()),
        ("i64::MIN opening", |v| v["accounts"][0]["opening"] = i64::MIN.into()),
        ("reminder date", |v| v["reminders"][0]["next"] = "soon".into()),
        ("amount past i64", |v| v["reminders"][0]["amt"] = (u64::MAX).into()),
        ("key date", |v| v["security"]["keySaved"] = "yesterday".into()),
    ];
    for (what, f) in breaks {
        let mut v = good.clone();
        f(&mut v);
        assert_eq!(Book::from_json(&v.to_string()), Err(LoadError::Damaged), "{what}");
    }
    let mut v = good.clone();
    v["accounts"][0]["txns"][0]["amt"] = (-i64::MAX).into();
    assert!(Book::from_json(&v.to_string()).is_ok(), "the largest amounts still load");
}

#[test]
fn sums_stop_at_the_largest_amount_instead_of_wrapping() {
    let mut b = sample();
    for a in &mut b.accounts {
        a.opening = i64::MAX - 1;
        for t in &mut a.txns {
            t.amt = i64::MAX - 7;
        }
    }
    assert_eq!(b.net_worth(), i64::MAX);
    assert_eq!(b.accounts[0].balance(), i64::MAX);
    for a in &mut b.accounts {
        a.opening = -i64::MAX;
        for t in &mut a.txns {
            t.amt = -i64::MAX;
        }
    }
    assert_eq!(b.net_worth(), -i64::MAX, "never i64::MIN, so it can be negated");
    let mut s = crate::testkit::sample();
    s.replace_book(&b.to_json()).unwrap();
    for v in ["view-reports", "view-bills", "view-all", "reconcile"] {
        crate::testkit::go(&mut s, crate::controller::Intent::Menu { id: v.into() });
    }
    for id in ["cat", "payee", "incexp", "worth", "txns"] {
        crate::testkit::go(&mut s, crate::controller::Intent::RepOpen { id: id.into() });
    }
}

#[test]
fn damaged_books_are_refused() {
    for bad in [r#"{"seq":1,"accounts":5}"#, "not json", r#"{"seq":1.5}"#, "[]"] {
        assert_eq!(Book::from_json(bad), Err(LoadError::Damaged), "{bad}");
    }
}

#[test]
fn each_transfer_line_of_a_split_has_its_own_leg_kept_in_step() {
    let mut b = sample();
    let chk = b.accounts.iter().position(|a| a.id == "chk").unwrap();
    let bal = |b: &Book, id: &str| b.acct(id).unwrap().balance();
    let (sav0, visa0) = (bal(&b, "sav"), bal(&b, "visa"));
    let line = |cat: &str, memo: &str, amt: i64| Line {
        cat: cat.into(),
        memo: memo.into(),
        amt,
        link: None,
        extra: Map::new(),
    };
    let id = b.next_id();
    b.accounts[chk].txns.push(Txn {
        qid: None,
        id,
        date: "2026-12-10".into(),
        num: "".into(),
        payee: "Paycheck".into(),
        cat: "".into(),
        amt: 100000,
        clr: Clr::No,
        hand: true,
        link: None,
        memo: "".into(),
        split: Some(vec![
            line("Income: Pension", "", 130000),
            line("Transfer: Acme Savings", "to savings", -20000),
            line("Transfer: Acme Visa", "", -10000),
        ]),
        unrev: None,
        dl: None,
        bank: None,
        fitid: None,
        extra: Map::new(),
    });
    b.sync_transfer(chk, id);
    assert_eq!((bal(&b, "sav"), bal(&b, "visa")), (sav0 + 20000, visa0 + 10000));
    let leg = b.acct("sav").unwrap().txns.iter().find(|t| t.memo == "to savings").unwrap().clone();
    assert_eq!(
        (leg.cat.as_str(), leg.payee.as_str(), leg.date.as_str()),
        ("Transfer: Acme Checking", "Paycheck", "2026-12-10")
    );
    assert_eq!(b.split_of(&leg).map(|(_, t)| t.id), Some(id));

    // The savings line changes and the Visa line goes: its leg goes with it, and nothing else moves.
    let t = b.accounts[chk].txns.iter_mut().find(|t| t.id == id).unwrap();
    let was: Vec<String> = t.split.iter().flatten().filter_map(|l| l.link.clone()).collect();
    let ls = t.split.as_mut().unwrap();
    ls[1].amt = -25000;
    ls[0].amt = 125000;
    ls.pop();
    b.sync_transfer(chk, id);
    b.drop_legs(&was);
    assert_eq!((bal(&b, "sav"), bal(&b, "visa")), (sav0 + 25000, visa0));
    assert_eq!(
        b.acct("sav").unwrap().txns.iter().filter(|t| t.payee == "Paycheck").count(),
        1,
        "updated, not made again"
    );

    // A copy (Duplicate, autofill, a bill) gets legs of its own; the original keeps its leg.
    let mut copy = b.accounts[chk].txns.iter().find(|t| t.id == id).unwrap().clone();
    copy.id = b.next_id();
    let cid = copy.id;
    b.accounts[chk].txns.push(copy);
    b.sync_transfer(chk, cid);
    assert_eq!(bal(&b, "sav"), sav0 + 50000);
    assert!(b.split_of(&leg).is_some_and(|(_, t)| t.id == id));

    // Deleting the original (as the register does) takes only its own leg.
    let gone: Vec<String> = b.accounts[chk]
        .txns
        .iter()
        .find(|t| t.id == id)
        .unwrap()
        .split
        .iter()
        .flatten()
        .filter_map(|l| l.link.clone())
        .collect();
    b.accounts[chk].txns.retain(|t| t.id != id);
    b.drop_legs(&gone);
    assert_eq!(bal(&b, "sav"), sav0 + 25000);
}

#[test]
fn transfers_follow_their_category() {
    let mut b = sample();
    let chk = b.accounts.iter().position(|a| a.id == "chk").unwrap();
    let id = b.next_id();
    let t = Txn {
        qid: None,
        id,
        date: "2026-12-10".into(),
        num: "".into(),
        payee: "Move".into(),
        cat: "Transfer: Acme Savings".into(),
        amt: -5000,
        clr: Clr::No,
        hand: true,
        link: None,
        memo: "".into(),
        split: None,
        unrev: None,
        dl: None,
        bank: None,
        fitid: None,
        extra: Map::new(),
    };
    b.accounts[chk].txns.push(t);
    let before_sav = b.acct("sav").unwrap().balance();
    b.sync_transfer(chk, id);
    assert_eq!(b.acct("sav").unwrap().balance(), before_sav + 5000);
    b.accounts[chk].txns.iter_mut().find(|t| t.id == id).unwrap().cat = "Household".into();
    b.sync_transfer(chk, id);
    assert_eq!(b.acct("sav").unwrap().balance(), before_sav);
}

#[test]
fn a_transfer_moved_to_another_account_takes_its_other_side_along() {
    use crate::controller::Intent;
    use crate::testkit::{go, sample, with};
    let mut s = sample();
    let n = |s: &crate::controller::Session, a: &str| {
        s.book.acct(a).unwrap().txns.iter().filter(|t| t.payee == "Move it").count()
    };
    go(&mut s, Intent::Edit { id: None });
    with(
        &mut s,
        Intent::SaveEdit,
        &[("edit.payee", "Move it"), ("edit.out", "10.00"), ("edit.cat", "Transfer: Acme Savings")],
    );
    assert_eq!((n(&s, "sav"), n(&s, "visa")), (1, 0));
    let id = s.ui.reg.sel.unwrap();
    go(&mut s, Intent::Edit { id: Some(id) });
    with(&mut s, Intent::SaveEdit, &[("edit.cat", "Transfer: Acme Visa")]);
    assert_eq!((n(&s, "sav"), n(&s, "visa")), (0, 1));
    let t = s.cur().unwrap().txn(id).unwrap().clone();
    assert_eq!(s.book.find_linked(t.link.as_deref(), t.id).map(|(a, _)| s.book.accounts[a].id.as_str()), Some("visa"));
}

#[test]
fn a_split_line_that_stops_being_a_transfer_takes_its_other_side_away() {
    use crate::controller::Intent;
    use crate::testkit::{go, sample, with};
    let mut s = sample();
    let legs = |s: &crate::controller::Session| {
        s.book.acct("sav").unwrap().txns.iter().filter(|t| t.payee == "Paycheck").count()
    };
    go(&mut s, Intent::Edit { id: None });
    with(&mut s, Intent::OpenSplit { id: None }, &[("edit.payee", "Paycheck"), ("edit.in", "500.00")]);
    with(
        &mut s,
        Intent::SplitDone,
        &[
            ("split.0.cat", "Income: Pension"),
            ("split.0.amt", "300.00"),
            ("split.1.cat", "Transfer: Acme Savings"),
            ("split.1.amt", "200.00"),
        ],
    );
    go(&mut s, Intent::SaveEdit);
    assert_eq!(legs(&s), 1);
    let id = s.ui.reg.sel.unwrap();
    go(&mut s, Intent::Edit { id: Some(id) });
    go(&mut s, Intent::OpenSplit { id: Some(id) });
    with(&mut s, Intent::SplitDone, &[("split.1.cat", "Gifts")]);
    go(&mut s, Intent::SaveEdit);
    assert_eq!(legs(&s), 0);
    assert!(s.book.find_linked(Some("no such link"), 0).is_none());
}

fn move_txn(b: &mut Book, ai: usize, amt: i64, cat: &str, split: Option<Vec<Line>>) -> i64 {
    let id = b.next_id();
    b.accounts[ai].txns.push(Txn {
        qid: None,
        id,
        date: "2026-12-10".into(),
        num: "".into(),
        payee: "Move".into(),
        cat: cat.into(),
        amt,
        clr: Clr::No,
        hand: true,
        link: None,
        memo: "".into(),
        split,
        unrev: None,
        dl: None,
        bank: None,
        fitid: None,
        extra: Map::new(),
    });
    id
}

#[test]
fn editing_a_transfer_changes_its_other_side_too() {
    let mut b = sample();
    let chk = b.accounts.iter().position(|a| a.id == "chk").unwrap();
    let id = move_txn(&mut b, chk, -5000, "Transfer: Acme Savings", None);
    b.sync_transfer(chk, id);
    let t = b.accounts[chk].txns.iter_mut().find(|t| t.id == id).unwrap();
    (t.date, t.payee) = ("2026-12-08".into(), "Moved".into());
    b.sync_transfer(chk, id);
    let leg = b.acct("sav").unwrap().txns.iter().find(|t| t.link.is_some() && t.payee == "Moved").unwrap();
    assert_eq!(leg.date, "2026-12-08");
    assert_eq!(
        b.acct("sav").unwrap().txns.iter().filter(|t| t.payee.starts_with("Move")).count(),
        1,
        "updated, not made again"
    );
}

#[test]
fn editing_a_split_lines_memo_changes_its_leg() {
    let mut b = sample();
    let chk = b.accounts.iter().position(|a| a.id == "chk").unwrap();
    let line = |cat: &str, memo: &str, amt: i64| Line {
        cat: cat.into(),
        memo: memo.into(),
        amt,
        link: None,
        extra: Map::new(),
    };
    let ls = vec![line("Gifts", "", -1000), line("Transfer: Acme Savings", "first", -2000)];
    let id = move_txn(&mut b, chk, -3000, "", Some(ls));
    b.sync_transfer(chk, id);
    let leg_memo = |b: &Book| b.acct("sav").unwrap().txns.iter().find(|t| t.payee == "Move").unwrap().memo.clone();
    assert_eq!(leg_memo(&b), "first");
    b.accounts[chk].txns.iter_mut().find(|t| t.id == id).unwrap().split.as_mut().unwrap()[1].memo = "second".into();
    b.sync_transfer(chk, id);
    assert_eq!(leg_memo(&b), "second");
}

#[test]
fn a_transfer_to_its_own_account_makes_no_other_side() {
    let mut b = sample();
    let chk = b.accounts.iter().position(|a| a.id == "chk").unwrap();
    let before: usize = b.accounts.iter().map(|a| a.txns.len()).sum();
    let id = move_txn(&mut b, chk, -5000, "Transfer: Acme Checking", None);
    b.sync_transfer(chk, id);
    assert_eq!(b.accounts.iter().map(|a| a.txns.len()).sum::<usize>(), before + 1);
    assert_eq!(b.accounts[chk].txn(id).unwrap().link, None);
}

#[test]
fn the_date_and_type_filters_stop_at_their_edges() {
    let b = sample();
    let a = b.acct("chk").unwrap();
    let t = |date: &str, amt: i64| Txn { date: date.into(), amt, ..a.txns[0].clone() };
    let shows = |f: &Filters, t: &Txn| f.shows(t, a, "2026-12-10");
    let mut f = Filters::default();
    f.set("date", "last30");
    for (d, want) in [("2026-11-10", true), ("2026-11-09", false), ("2026-12-10", true), ("2026-12-11", false)] {
        assert_eq!(shows(&f, &t(d, -100)), want, "{d}");
    }
    let mut f = Filters::default();
    f.set("type", "in");
    assert!(shows(&f, &t("2026-12-10", 1)) && !shows(&f, &t("2026-12-10", 0)) && !shows(&f, &t("2026-12-10", -1)));
    f.set("type", "out");
    assert!(shows(&f, &t("2026-12-10", -1)) && !shows(&f, &t("2026-12-10", 0)) && !shows(&f, &t("2026-12-10", 1)));
}

#[test]
fn a_saved_books_entered_bills_are_checked_on_load() {
    let good: Value = serde_json::from_str(&sample().to_json()).unwrap();
    let mut v = good.clone();
    v["entered"][0]["date"] = "soon".into();
    assert_eq!(Book::from_json(&v.to_string()), Err(LoadError::Damaged));
    let mut v = good;
    v["entered"][0]["amt"] = i64::MIN.into();
    assert_eq!(Book::from_json(&v.to_string()), Err(LoadError::Damaged));
}
