use crate::controller::{Col, Intent};
use crate::model::Clr;
use crate::testkit::{go, sample, with};

#[test]
fn add_undo_redo() {
    let mut s = sample();
    let n = s.cur().unwrap().txns.len();
    go(&mut s, Intent::Edit { id: None });
    with(&mut s, Intent::SaveEdit, &[("edit.date", "12/9/2026"), ("edit.payee", "Chevron"), ("edit.out", "61.20")]);
    assert_eq!(s.cur().unwrap().txns.len(), n + 1);
    assert_eq!(s.ui.msg.as_ref().unwrap().text, "Added “Chevron”, 61.20.");
    go(&mut s, Intent::Undo);
    assert_eq!(s.cur().unwrap().txns.len(), n);
    go(&mut s, Intent::Redo);
    assert_eq!(s.cur().unwrap().txns.len(), n + 1);
    assert_eq!(s.ui.msg.as_ref().unwrap().text, "Redid adding “Chevron”.");
}

#[test]
fn bad_input_is_refused_in_plain_words() {
    let mut s = sample();
    go(&mut s, Intent::Edit { id: None });
    let r = with(&mut s, Intent::SaveEdit, &[("edit.payee", "Test")]);
    assert!(s.ui.edit.as_ref().unwrap().error.contains("Type an amount under Payment or Deposit"));
    assert_eq!(r.invalid.as_deref(), Some("edit.out"));
    with(&mut s, Intent::SaveEdit, &[("edit.date", "13/45/2026"), ("edit.out", "5")]);
    assert!(s.ui.edit.as_ref().unwrap().error.contains("month/day/year"));
}

#[test]
fn a_split_keeps_its_lines_unknown_fields_through_the_split_window() {
    let mut s = sample();
    let id = s.cur().unwrap().txns.iter().find(|t| t.split.is_some()).unwrap().id;
    let ai = s.cur_index().unwrap();
    let t = s.book.accounts[ai].txns.iter_mut().find(|t| t.id == id).unwrap();
    t.split.as_mut().unwrap()[0].extra.insert("future".into(), 1.into());
    go(&mut s, Intent::Edit { id: Some(id) });
    go(&mut s, Intent::OpenSplit { id: Some(id) });
    go(&mut s, Intent::SplitDone);
    go(&mut s, Intent::SaveEdit);
    let t = s.cur().unwrap().txn(id).unwrap();
    assert!(s.ui.edit.is_none() && s.ui.split.is_none());
    assert_eq!(t.split.as_ref().unwrap()[0].extra.get("future"), Some(&1.into()));
}

#[test]
fn a_transfer_line_in_a_split_moves_the_money_and_its_leg_points_back() {
    let mut s = sample();
    let sav = |s: &crate::controller::Session| s.book.acct("sav").unwrap().balance();
    let sav0 = sav(&s);
    go(&mut s, Intent::Edit { id: None });
    with(
        &mut s,
        Intent::OpenSplit { id: None },
        &[("edit.date", "12/9/2026"), ("edit.payee", "Paycheck"), ("edit.in", "500.00")],
    );
    with(
        &mut s,
        Intent::SplitDone,
        &[
            ("split.0.cat", "Income: Pension"),
            ("split.0.amt", "700.00"),
            ("split.1.cat", "Transfer: Acme Savings"),
            ("split.1.memo", "rainy day"),
            ("split.1.amt", "-200.00"),
        ],
    );
    go(&mut s, Intent::SaveEdit);
    assert!(s.ui.edit.is_none(), "{:?}", s.ui.edit.as_ref().map(|e| &e.error));
    assert_eq!(sav(&s), sav0 + 20000);
    let id = s.ui.reg.sel.unwrap();

    go(&mut s, Intent::OpenAccount { id: "sav".into() });
    let leg = s.cur().unwrap().txns.iter().find(|t| t.memo == "rainy day").unwrap().id;
    go(&mut s, Intent::Edit { id: Some(leg) });
    assert!(s.ui.edit.is_none());
    assert_eq!(
        s.ui.msg.as_ref().unwrap().text,
        "This is one line of a split in Acme Checking: “Paycheck” on 12/9/2026. Change it there."
    );
    go(&mut s, Intent::Select { id: leg });
    crate::register::delete_selected(&mut s);
    assert_eq!(sav(&s), sav0 + 20000, "the leg is not deleted on its own");

    go(&mut s, Intent::OpenAccount { id: "chk".into() });
    go(&mut s, Intent::Select { id });
    crate::register::delete_selected(&mut s);
    assert_eq!(sav(&s), sav0);
    assert_eq!(s.ui.msg.as_ref().unwrap().text, "Deleted “Paycheck”, 500.00, and its transfer in the other account.");
}

#[test]
fn a_split_line_to_an_account_that_isnt_there_is_refused() {
    let mut s = sample();
    go(&mut s, Intent::Edit { id: None });
    with(&mut s, Intent::OpenSplit { id: None }, &[("edit.payee", "Paycheck"), ("edit.in", "500.00")]);
    with(
        &mut s,
        Intent::SplitDone,
        &[
            ("split.0.cat", "Income: Pension"),
            ("split.0.amt", "700.00"),
            ("split.1.cat", "Transfer: Nowhere"),
            ("split.1.amt", "-200.00"),
        ],
    );
    go(&mut s, Intent::SaveEdit);
    assert_eq!(
        s.ui.edit.as_ref().unwrap().error,
        "There is no other account called “Nowhere”. Choose one from the list. Open Split… to change that line."
    );
}

#[test]
fn a_memo_is_saved_and_shown_in_the_details() {
    let mut s = sample();
    let region = |r: &crate::controller::Reply| r.regions.iter().find(|(k, _)| k == "details").map(|(_, h)| h.clone());
    let id = s.cur().unwrap().txns.iter().find(|t| t.split.is_none() && t.memo.is_empty()).unwrap().id;
    go(&mut s, Intent::Edit { id: Some(id) });
    with(&mut s, Intent::SaveEdit, &[("edit.memo", "  birthday cake  ")]);
    assert_eq!(s.cur().unwrap().txn(id).unwrap().memo, "birthday cake");

    let r = go(&mut s, Intent::ToggleDetails);
    let h = region(&r).expect("details shown");
    assert!(h.contains("birthday cake"), "{h}");
    go(&mut s, Intent::Edit { id: Some(id) });
    let r = with(&mut s, Intent::SaveEdit, &[("edit.memo", "")]);
    assert!(region(&r).unwrap_or_default().contains(">None<"));

    go(&mut s, Intent::ToggleDetails);
    assert!(!s.ui.details);
    go(&mut s, Intent::Open { view: crate::controller::View::All });
    go(&mut s, Intent::ToggleDetails);
    assert!(!s.ui.details);
    assert_eq!(s.ui.msg.as_ref().unwrap().text, "Open an account’s register to see a transaction’s details.");
}

#[test]
fn a_split_leg_in_the_details_goes_back_to_its_split() {
    let mut s = sample();
    go(&mut s, Intent::OpenAccount { id: "mort".into() });
    let leg = s.cur().unwrap().txns.iter().rev().find(|t| t.link.is_some() && s.book.split_of(t).is_some()).unwrap().id;
    go(&mut s, Intent::Select { id: leg });
    let r = go(&mut s, Intent::ToggleDetails);
    let h = &r.regions.iter().find(|(k, _)| k == "details").unwrap().1;
    assert!(h.contains("One line of a split in Acme Checking."), "{h}");
    assert!(h.contains("disabled"), "Edit is off for a leg: {h}");
    let (_, src) = s.book.split_of(s.cur().unwrap().txn(leg).unwrap()).unwrap();
    let src = src.id;
    go(&mut s, Intent::GoTo { id: src });
    assert_eq!(s.cur().unwrap().id, "chk");
    assert_eq!(s.ui.reg.sel, Some(src));
}

#[test]
fn a_column_header_sorts_with_blanks_last_either_way() {
    let mut s = sample();
    let order = |s: &crate::controller::Session| crate::list::rows(s).iter().map(|(_, t)| t.amt).collect::<Vec<_>>();
    go(&mut s, Intent::Sort { col: Col::Out });
    let up = order(&s);
    let pays: Vec<i64> = up.iter().copied().take_while(|&a| a < 0).collect();
    assert!(pays.windows(2).all(|w| w[0] >= w[1]), "smallest payment first: {pays:?}");
    assert!(up[pays.len()..].iter().all(|&a| a >= 0), "deposits after every payment");
    go(&mut s, Intent::Sort { col: Col::Out });
    let down = order(&s);
    assert!(down[..pays.len()].windows(2).all(|w| w[0] <= w[1]), "largest payment first");
    assert!(down[pays.len()..].iter().all(|&a| a >= 0), "deposits still last");
    let r = go(&mut s, Intent::Sort { col: Col::Payee });
    assert!(r.regions.iter().any(|(k, h)| k == "sheet" && h.contains("aria-sort=\"ascending\"")));
    let names: Vec<String> = crate::list::rows(&s).iter().map(|(_, t)| t.payee.to_lowercase()).collect();
    assert!(names.windows(2).all(|w| w[0] <= w[1]));
    go(&mut s, Intent::Sort { col: Col::Acct });
    assert_eq!(s.ui.reg.sort.col, Col::Payee, "the register has no Account column");
    go(&mut s, Intent::Sort { col: Col::Date });
    let ids: Vec<i64> = crate::list::rows(&s).iter().map(|(_, t)| t.id).collect();
    assert_eq!(ids, s.cur().unwrap().txns.iter().map(|t| t.id).collect::<Vec<_>>());
}

#[test]
fn a_reconciled_row_keeps_its_mark() {
    let mut s = sample();
    let id = s.cur().unwrap().txns.iter().find(|t| t.clr == Clr::Reconciled).unwrap().id;
    go(&mut s, Intent::ToggleCleared { id });
    assert_eq!(s.cur().unwrap().txn(id).unwrap().clr, Clr::Reconciled);
}

#[test]
fn date_keys_answer_with_the_new_date() {
    let mut s = sample();
    let r =
        with(&mut s, Intent::DateKey { key: "m".into(), field: "edit.date".into() }, &[("edit.date", "12/10/2026")]);
    assert_eq!(r.values.get("edit.date").map(String::as_str), Some("12/1/2026"));
}

fn plain_row(s: &crate::controller::Session) -> i64 {
    s.cur().unwrap().txns.iter().rev().find(|t| t.clr == Clr::No && t.split.is_none() && t.link.is_none()).unwrap().id
}

#[test]
fn duplicate_makes_an_uncleared_copy_on_the_same_date_and_opens_it() {
    let mut s = sample();
    let id = s
        .cur()
        .unwrap()
        .txns
        .iter()
        .rev()
        .find(|t| t.clr == Clr::Reconciled && t.split.is_none() && t.link.is_none())
        .unwrap()
        .id;
    let ai = s.cur_index().unwrap();
    s.book.accounts[ai].txns.iter_mut().find(|t| t.id == id).unwrap().qid = Some("Q-GUID".into());
    let t = s.cur().unwrap().txn(id).unwrap().clone();
    go(&mut s, Intent::Select { id });
    go(&mut s, Intent::Duplicate);
    let e = s.ui.edit.as_ref().expect("the copy opens for editing");
    let copy = s.cur().unwrap().txn(e.id.unwrap()).unwrap();
    assert_ne!(copy.id, id);
    assert_eq!(copy.qid, None, "the copy isn’t the one Quicken has");
    assert_eq!(
        (copy.date.as_str(), copy.payee.as_str(), copy.amt, copy.clr),
        (t.date.as_str(), t.payee.as_str(), t.amt, Clr::No)
    );
    go(&mut s, Intent::Duplicate);
    assert_eq!(
        s.cur().unwrap().txns.iter().filter(|x| x.payee == t.payee && x.date == t.date).count(),
        2,
        "not while editing"
    );
}

#[test]
fn a_transfer_into_a_closed_account_is_not_duplicated() {
    let mut s = sample();
    let ai = s.cur_index().unwrap();
    let t = s.book.accounts[ai].txns.iter_mut().rev().find(|t| t.split.is_none() && t.link.is_none()).unwrap();
    t.cat = "Transfer: Credit Union Checking".into();
    let id = t.id;
    let n = s.cur().unwrap().txns.len();
    go(&mut s, Intent::Select { id });
    go(&mut s, Intent::Duplicate);
    assert_eq!(s.cur().unwrap().txns.len(), n);
    assert!(s.ui.msg.as_ref().unwrap().text.starts_with("This can’t be duplicated: Credit Union Checking is closed."));
}

#[test]
fn a_closed_account_refuses_changes_until_reopened() {
    let mut s = sample();
    go(&mut s, Intent::OpenAccount { id: "cu".into() });
    let id = s.cur().unwrap().txns[0].id;
    let n = s.cur().unwrap().txns.len();
    go(&mut s, Intent::Select { id });
    go(&mut s, Intent::Duplicate);
    assert_eq!(s.cur().unwrap().txns.len(), n);
    go(&mut s, Intent::Edit { id: None });
    assert!(s.ui.edit.is_none());
    assert_eq!(s.ui.msg.as_ref().unwrap().text, "This account is closed. Click Reopen account above to make changes.");
    go(&mut s, Intent::Reopen);
    assert!(!s.cur().unwrap().closed);
    assert_eq!(s.ui.msg.as_ref().unwrap().text, "Credit Union Checking is open again.");
    go(&mut s, Intent::Undo);
    assert!(s.cur().unwrap().closed);
}

#[test]
fn editing_a_row_that_is_gone_does_nothing() {
    let mut s = sample();
    go(&mut s, Intent::Edit { id: Some(999_999) });
    assert!(s.ui.edit.is_none());
}

#[test]
fn saving_refuses_each_kind_of_mistake_in_plain_words() {
    let mut s = sample();
    go(&mut s, Intent::Edit { id: None });
    let cases = [
        (vec![("edit.payee", " "), ("edit.out", "5")], "Type who the payee is.", Some("edit.payee")),
        (
            vec![("edit.payee", "Shop"), ("edit.out", ""), ("edit.in", "five")],
            "Type the deposit as a number",
            Some("edit.in"),
        ),
        (vec![("edit.out", "5"), ("edit.in", "6")], "Use either Payment or Deposit, not both.", Some("edit.out")),
        (
            vec![("edit.in", ""), ("edit.cat", "Transfer: Credit Union Checking")],
            "Credit Union Checking is closed. Reopen it first",
            Some("edit.cat"),
        ),
    ];
    for (fields, msg, field) in cases {
        let r = with(&mut s, Intent::SaveEdit, &fields);
        let e = s.ui.edit.as_ref().expect("still editing");
        assert!(e.error.starts_with(msg), "{}", e.error);
        assert_eq!(r.invalid.as_deref(), field);
    }
}

#[test]
fn split_lines_that_dont_add_up_to_the_amount_are_refused() {
    let mut s = sample();
    go(&mut s, Intent::Edit { id: None });
    with(&mut s, Intent::OpenSplit { id: None }, &[("edit.payee", "Target"), ("edit.out", "30.00")]);
    with(
        &mut s,
        Intent::SplitDone,
        &[
            ("split.0.cat", "Groceries"),
            ("split.0.amt", "10.00"),
            ("split.1.cat", "Household"),
            ("split.1.amt", "20.00"),
        ],
    );
    with(&mut s, Intent::SaveEdit, &[("edit.out", "35.00")]);
    assert_eq!(
        s.ui.edit.as_ref().unwrap().error,
        "The split lines add up to 30.00, but the amount is 35.00. Open Split… to fix it."
    );
}

#[test]
fn a_split_left_with_one_line_becomes_a_plain_category() {
    let mut s = sample();
    go(&mut s, Intent::Edit { id: None });
    with(&mut s, Intent::OpenSplit { id: None }, &[("edit.payee", "Target"), ("edit.out", "30.00")]);
    with(&mut s, Intent::SplitDone, &[("split.0.cat", "Groceries"), ("split.0.amt", "30.00")]);
    let d = &s.ui.edit.as_ref().unwrap().draft;
    assert!(d.split.is_none());
    assert_eq!((d.cat.as_str(), d.out.as_str()), ("Groceries", "30.00"));
}

#[test]
fn the_split_window_removes_lines_but_never_the_last_and_holds_undo() {
    let mut s = sample();
    go(&mut s, Intent::Edit { id: None });
    with(&mut s, Intent::OpenSplit { id: None }, &[("edit.payee", "Target"), ("edit.out", "30.00")]);
    let n = s.ui.split.as_ref().unwrap().lines.len();
    go(&mut s, Intent::SplitRemoveLine { n: 99 });
    assert_eq!(s.ui.split.as_ref().unwrap().lines.len(), n);
    for _ in 0..n {
        go(&mut s, Intent::SplitRemoveLine { n: 0 });
    }
    assert_eq!(s.ui.split.as_ref().unwrap().lines.len(), 1);
    let book = s.book_json();
    go(&mut s, Intent::Undo);
    go(&mut s, Intent::Redo);
    assert!(s.ui.split.is_some());
    assert_eq!(s.book_json(), book);
}

#[test]
fn deleting_a_split_with_two_transfer_lines_says_both_legs_went() {
    let mut s = sample();
    go(&mut s, Intent::Edit { id: None });
    with(&mut s, Intent::OpenSplit { id: None }, &[("edit.payee", "Moving money"), ("edit.out", "300.00")]);
    with(
        &mut s,
        Intent::SplitDone,
        &[
            ("split.0.cat", "Transfer: Acme Savings"),
            ("split.0.amt", "100.00"),
            ("split.1.cat", "Transfer: Acme Visa"),
            ("split.1.amt", "200.00"),
        ],
    );
    go(&mut s, Intent::SaveEdit);
    let id = s.ui.reg.sel.unwrap();
    go(&mut s, Intent::Select { id });
    go(&mut s, Intent::Delete);
    assert_eq!(
        s.ui.msg.as_ref().unwrap().text,
        "Deleted “Moving money”, 300.00, and its 2 transfers in other accounts."
    );
}

#[test]
fn mark_reviewed_with_nothing_new_says_so() {
    let mut s = sample();
    for a in &mut s.book.accounts {
        for t in &mut a.txns {
            t.unrev = None;
        }
    }
    let id = plain_row(&s);
    go(&mut s, Intent::Review { id: Some(id) });
    assert_eq!(s.ui.msg.as_ref().unwrap().text, "Everything from the bank has been reviewed.");
}

#[test]
fn the_split_window_refuses_a_line_it_cant_read_even_when_the_rest_add_up() {
    let mut s = sample();
    go(&mut s, Intent::Edit { id: None });
    with(&mut s, Intent::OpenSplit { id: None }, &[("edit.payee", "Target"), ("edit.out", "30.00")]);
    with(
        &mut s,
        Intent::SplitDone,
        &[("split.0.cat", "Groceries"), ("split.0.amt", "30.00"), ("split.1.cat", "Household"), ("split.1.amt", "abc")],
    );
    assert!(s.ui.split.is_some());
    with(&mut s, Intent::SplitDone, &[("split.1.amt", "5.00")]);
    assert!(s.ui.split.is_some(), "lines that add up to more are refused too");
    with(&mut s, Intent::SplitDone, &[("split.0.amt", "25.00")]);
    assert!(s.ui.split.is_none());
}
