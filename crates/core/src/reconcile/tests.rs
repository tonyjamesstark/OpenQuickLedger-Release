use super::*;
use crate::model::Clr;
use crate::testkit::{go, sample, with};

fn diff(s: &Session) -> i64 {
    let (ai, r) = cur_rec(s).unwrap();
    figures(&s.book.accounts[ai], &r).diff
}

#[test]
fn visa_statement_balances_after_netflix() {
    let mut s = sample();
    go(&mut s, Intent::OpenAccount { id: "visa".into() });
    go(&mut s, Intent::Menu { id: "reconcile".into() });
    assert_eq!(s.ui.form.as_ref().unwrap().val("date"), "12/8/2026");
    with(
        &mut s,
        Intent::FormSubmit,
        &[("form.date", "12/8/2026"), ("form.bal", "1,151.85"), ("form.int", "14.32"), ("form.fee", "")],
    );
    assert_eq!(s.ui.view, View::Reconcile);
    assert_eq!(diff(&s), 1549);
    let netflix = s
        .cur()
        .unwrap()
        .txns
        .iter()
        .find(|t| t.payee == "Netflix" && t.clr == Clr::No && t.date <= "2026-12-08".into())
        .unwrap()
        .id;
    go(&mut s, Intent::RecTick { id: netflix });
    assert_eq!(diff(&s), 0);
    go(&mut s, Intent::RecFinish);
    assert_eq!(s.ui.view, View::Account);
    assert!(s.ui.msg.as_ref().unwrap().text.starts_with("Reconciled to the Dec 8 statement. 7 transactions marked R."));
    go(&mut s, Intent::Undo);
    assert!(recon(s.cur().unwrap()).is_some());
}

fn start(s: &mut Session, id: &str, bal: &str) {
    go(s, Intent::OpenAccount { id: id.into() });
    go(s, Intent::Menu { id: "reconcile".into() });
    with(s, Intent::FormSubmit, &[("form.bal", bal)]);
    assert_eq!(s.ui.view, View::Reconcile, "{:?}", s.ui.form.as_ref().map(|f| &f.err));
}

#[test]
fn a_loans_statement_takes_the_amount_owed_as_printed() {
    let mut s = sample();
    let owed = -s.book.acct("mort").unwrap().cleared();
    assert!(owed > 0);
    start(&mut s, "mort", &m(owed));
    assert_eq!(diff(&s), 0);
    go(&mut s, Intent::RecFinish);
    assert_eq!(s.ui.view, View::Account);
    assert!(s.ui.msg.as_ref().unwrap().text.starts_with("Reconciled to the"));
}

#[test]
fn an_adjustment_leaves_the_register_at_the_statement_for_each_kind_of_account() {
    for (id, bal, want) in [
        ("citi", "312.40", -31240),
        ("mort", "80,000.00", -8_000_000),
        ("chk", "1,000.00", 100_000),
        ("sav", "0.50", 50),
    ] {
        let mut s = sample();
        start(&mut s, id, bal);
        assert_ne!(diff(&s), 0, "{id}");
        go(&mut s, Intent::RecFinish);
        go(&mut s, Intent::RecAdjust);
        let a = s.cur().unwrap();
        assert_eq!(a.cleared(), want, "{id}");
        assert!(a.txns.iter().all(|t| t.clr != Clr::Cleared), "{id}");
    }
}

#[test]
fn the_clr_list_counts_deposits_and_payments_by_the_accounts_own_signs() {
    for (id, plus_is_in) in [("chk", true), ("citi", false), ("mort", false)] {
        let mut s = sample();
        go(&mut s, Intent::OpenAccount { id: id.into() });
        let ai = s.cur_index().unwrap();
        let next = s.book.next_id();
        let a = &mut s.book.accounts[ai];
        for t in a.txns.iter_mut().filter(|t| t.clr == Clr::Cleared) {
            t.clr = Clr::No;
        }
        for (k, amt) in [500, -300, -200, -100].into_iter().enumerate() {
            a.txns.push(Txn {
                qid: None,
                id: next + k as i64,
                date: "2026-12-01".into(),
                num: String::new(),
                payee: "T".into(),
                cat: String::new(),
                amt,
                clr: Clr::Cleared,
                hand: true,
                link: None,
                memo: String::new(),
                split: None,
                unrev: None,
                dl: None,
                bank: None,
                fitid: None,
                extra: Default::default(),
            });
        }
        let r = Recon { date: "2026-12-08".into(), bal: 0, added: Default::default() };
        let f = figures(&s.book.accounts[ai], &r);
        let (inn, out) = ((1, 500), (3, 600));
        assert_eq!((f.adds, f.subs), if plus_is_in { (inn, out) } else { (out, inn) }, "{id}");
    }
}

#[test]
fn adjustment_closes_the_gap() {
    let mut s = sample();
    go(&mut s, Intent::OpenAccount { id: "citi".into() });
    go(&mut s, Intent::Menu { id: "reconcile".into() });
    with(&mut s, Intent::FormSubmit, &[("form.bal", "312.40")]);
    let d = diff(&s);
    assert_ne!(d, 0);
    go(&mut s, Intent::RecFinish);
    go(&mut s, Intent::RecAdjust);
    assert!(s.ui.msg.as_ref().unwrap().text.ends_with(&format!("An adjustment of {} was added.", m(d.abs()))));
    assert!(s.cur().unwrap().txns.iter().any(|t| t.payee == "Reconcile adjustment" && t.clr == Clr::Reconciled));
    assert_eq!(s.cur().unwrap().cleared(), -31_240, "what the card owes now matches the statement");
}

fn html(r: &crate::controller::Reply) -> String {
    r.regions.iter().map(|(_, h)| h.as_str()).collect()
}

fn start_citi(s: &mut Session, bal: &str) {
    go(s, Intent::OpenAccount { id: "citi".into() });
    go(s, Intent::Menu { id: "reconcile".into() });
    with(s, Intent::FormSubmit, &[("form.bal", bal)]);
    assert_eq!(s.ui.view, View::Reconcile);
}

#[test]
fn a_closed_account_or_no_register_is_not_reconciled() {
    let mut s = sample();
    go(&mut s, Intent::RepOpen { id: "cat".into() });
    assert_eq!(s.ui.view, View::Reports);
    go(&mut s, Intent::Menu { id: "reconcile".into() });
    assert!(s.ui.form.is_none());
    assert_eq!(s.ui.msg.as_ref().unwrap().text, "Open an account’s register first: click it on the left.");
    go(&mut s, Intent::OpenAccount { id: "cu".into() });
    go(&mut s, Intent::Menu { id: "reconcile".into() });
    assert!(s.ui.form.is_none());
    assert!(s.ui.msg.as_ref().unwrap().text.starts_with("This account is closed."));
}

#[test]
fn the_statement_step_refuses_what_it_cant_read_and_keeps_what_was_typed() {
    let mut s = sample();
    go(&mut s, Intent::OpenAccount { id: "citi".into() });
    go(&mut s, Intent::Menu { id: "reconcile".into() });
    let cases = [
        (vec![("form.date", "13/45/2026"), ("form.bal", "10.00")], "Type the statement ending date", "date"),
        (vec![("form.date", "12/8/2026"), ("form.bal", "")], "Type the ending balance", "bal"),
        (vec![("form.bal", "10.00"), ("form.int", "-3")], "Type interest charged as an amount", "int"),
        (vec![("form.int", ""), ("form.fee", "lots")], "Type fees charged as an amount", "fee"),
    ];
    for (fields, msg, field) in cases {
        let r = with(&mut s, Intent::FormSubmit, &fields);
        let f = s.ui.form.as_ref().expect("the form stays open");
        assert!(f.err.starts_with(msg), "{}", f.err);
        assert_eq!(r.invalid, Some(format!("form.{field}")));
        assert_eq!(s.ui.view, View::Account);
    }
}

#[test]
fn editing_the_statement_replaces_the_interest_it_added() {
    let mut s = sample();
    go(&mut s, Intent::OpenAccount { id: "citi".into() });
    go(&mut s, Intent::Menu { id: "reconcile".into() });
    with(&mut s, Intent::FormSubmit, &[("form.bal", "300.00"), ("form.int", "4.10"), ("form.fee", "35")]);
    let n = s.cur().unwrap().txns.len();
    go(&mut s, Intent::RecStatement);
    let f = s.ui.form.as_ref().unwrap();
    assert_eq!((f.val("bal"), f.val("int"), f.val("fee")), ("300.00", "4.10", "35.00"));
    with(&mut s, Intent::FormSubmit, &[("form.bal", "300.00"), ("form.int", "5.00"), ("form.fee", "")]);
    let a = s.cur().unwrap();
    assert_eq!(a.txns.len(), n - 1);
    assert!(a.txns.iter().any(|t| t.payee == "Interest charge" && t.amt == -500 && t.clr == Clr::Cleared));
    assert!(!a.txns.iter().any(|t| t.payee == "Card fee"));
    go(&mut s, Intent::Undo);
    assert!(s.cur().unwrap().txns.iter().any(|t| t.payee == "Card fee"));
}

#[test]
fn a_missing_transaction_is_added_cleared_or_refused_in_plain_words() {
    let mut s = sample();
    start_citi(&mut s, "312.40");
    go(&mut s, Intent::RecAdd);
    let cases = [
        (vec![("form.date", "02/30/2026")], "Type the date", "date"),
        (vec![("form.date", "12/8/2026"), ("form.payee", " ")], "Type who the payee is.", "payee"),
        (vec![("form.payee", "Costco"), ("form.amt", "0")], "Type the amount", "amt"),
        (
            vec![("form.payee", "Costco"), ("form.amt", "5"), ("form.cat", "Transfer: Nowhere Bank")],
            "There is no other account called “Nowhere Bank”.",
            "cat",
        ),
        (
            vec![("form.payee", "Costco"), ("form.amt", "5"), ("form.cat", "Transfer: Costco Citi Visa")],
            "There is no other account called “Costco Citi Visa”.",
            "cat",
        ),
    ];
    for (fields, msg, field) in cases {
        let r = with(&mut s, Intent::FormSubmit, &fields);
        let f = s.ui.form.as_ref().expect("the form stays open");
        assert!(f.err.starts_with(msg), "{}", f.err);
        assert_eq!(r.invalid, Some(format!("form.{field}")));
    }
    let before = diff(&s);
    with(
        &mut s,
        Intent::FormSubmit,
        &[("form.kind", "out"), ("form.payee", "Costco"), ("form.amt", "12.34"), ("form.cat", "Groceries")],
    );
    assert_eq!(s.ui.msg.as_ref().unwrap().text, "Added and cleared “Costco”, 12.34.");
    let t = s.cur().unwrap().txns.iter().find(|t| t.payee == "Costco" && t.amt == -1234).unwrap();
    assert_eq!((t.amt, t.clr, t.cat.as_str()), (-1234, Clr::Cleared, "Groceries"));
    assert_eq!(diff(&s), before - 1234);
}

#[test]
fn edit_shows_the_transaction_and_saves_the_change() {
    let mut s = sample();
    start_citi(&mut s, "312.40");
    let t = s.cur().unwrap().txns.iter().find(|t| t.clr != Clr::Reconciled).unwrap().clone();
    let r = go(&mut s, Intent::RecEdit { id: t.id });
    let f = s.ui.form.as_ref().unwrap();
    assert_eq!(
        (f.val("payee"), f.val("cat"), f.val("amt")),
        (t.payee.as_str(), t.cat.as_str(), m(t.amt.abs()).as_str())
    );
    assert!(html(&r).contains(&format!("Edit: {}", esc(&t.payee))));
    with(
        &mut s,
        Intent::FormSubmit,
        &[("form.kind", "in"), ("form.payee", "Refund"), ("form.amt", "1.00"), ("form.cat", "")],
    );
    assert_eq!(s.ui.msg.as_ref().unwrap().text, "Saved “Refund”, 1.00.");
    let u = s.cur().unwrap().txn(t.id).unwrap();
    assert_eq!((u.payee.as_str(), u.amt), ("Refund", 100));
}

#[test]
fn a_split_is_edited_here_only_by_date_and_payee() {
    let mut s = sample();
    go(&mut s, Intent::OpenAccount { id: "chk".into() });
    go(&mut s, Intent::Menu { id: "reconcile".into() });
    with(&mut s, Intent::FormSubmit, &[("form.bal", "1000.00")]);
    let t = s.cur().unwrap().txns.iter().find(|t| t.clr != Clr::Reconciled && t.split.is_some()).unwrap().clone();
    let r = go(&mut s, Intent::RecEdit { id: t.id });
    let h = html(&r);
    let n = t.split.as_ref().unwrap().len();
    assert!(h.contains(&format!("Split ({n})")) && h.contains(&format!("Split into {n} lines.")), "{h}");
    with(
        &mut s,
        Intent::FormSubmit,
        &[("form.kind", "out"), ("form.payee", "Mortgage"), ("form.amt", "1.00"), ("form.cat", "Groceries")],
    );
    let u = s.cur().unwrap().txn(t.id).unwrap();
    assert_eq!(
        (u.payee.as_str(), u.amt, u.cat.as_str(), u.split.as_ref().map(Vec::len)),
        ("Mortgage", t.amt, "", Some(n))
    );
}

#[test]
fn a_reconciled_transaction_cant_be_unticked() {
    let mut s = sample();
    go(&mut s, Intent::OpenAccount { id: "visa".into() });
    go(&mut s, Intent::Menu { id: "reconcile".into() });
    with(&mut s, Intent::FormSubmit, &[("form.bal", "1,151.85")]);
    let r = s.cur().unwrap().txns.iter().find(|t| t.clr == Clr::Reconciled).unwrap().id;
    let undo = s.undo_label().map(str::to_string);
    go(&mut s, Intent::RecTick { id: r });
    assert_eq!(s.cur().unwrap().txn(r).unwrap().clr, Clr::Reconciled);
    assert_eq!(s.undo_label().map(str::to_string), undo);
}

#[test]
fn not_balanced_can_wait_and_undo_of_the_start_goes_back_to_the_register() {
    let mut s = sample();
    start_citi(&mut s, "999.99");
    go(&mut s, Intent::RecFinish);
    assert!(matches!(s.ui.form.as_ref().unwrap().kind, FormKind::Rec(RecForm::NotBalanced { .. })));
    go(&mut s, Intent::RecLater);
    assert_eq!(s.ui.view, View::Account);
    assert!(s.ui.msg.as_ref().unwrap().text.starts_with("Your cleared marks are kept."));
    go(&mut s, Intent::Menu { id: "reconcile".into() });
    assert_eq!(s.ui.view, View::Reconcile);
    assert!(s.ui.msg.as_ref().unwrap().text.starts_with("Carrying on with the reconcile you started."));
    go(&mut s, Intent::Undo);
    assert_eq!(s.ui.view, View::Account);
    assert!(recon(s.cur().unwrap()).is_none());
}

#[test]
fn the_hint_names_a_transaction_that_is_exactly_the_difference_or_asks_to_check_each() {
    let mut s = sample();
    start_citi(&mut s, "312.40");
    let a = s.cur().unwrap();
    let r = recon(a).unwrap();
    let open: Vec<Txn> = a.txns.iter().filter(|t| t.clr != Clr::Reconciled).cloned().collect();
    let f = figures(a, &r);
    let h = hint(a, &r, &f);
    let exact = open.iter().any(|t| sign(a) * t.amt == f.diff || sign(a) * t.amt == -f.diff);
    assert_eq!(h.starts_with("Check each amount"), !exact, "{h}");
    with(&mut s, Intent::RecStatement, &[]);
    with(&mut s, Intent::FormSubmit, &[("form.bal", "0.01")]);
    let a = s.cur().unwrap();
    let r = recon(a).unwrap();
    assert!(hint(a, &r, &figures(a, &r)).starts_with("Check each amount against the statement."));
}

#[test]
fn with_everything_reconciled_the_list_says_so() {
    let mut s = sample();
    let ai = s.book.accounts.iter().position(|a| a.id == "citi").unwrap();
    for t in &mut s.book.accounts[ai].txns {
        t.clr = Clr::Reconciled;
    }
    go(&mut s, Intent::OpenAccount { id: "citi".into() });
    go(&mut s, Intent::Menu { id: "reconcile".into() });
    let r = with(&mut s, Intent::FormSubmit, &[("form.bal", "0")]);
    assert!(html(&r).contains("Nothing left to clear."));
}
