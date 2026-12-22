use crate::controller::{Col, Intent, View};
use crate::model::Clr;
use crate::testkit::{go, sample};

use crate::controller::ContextTarget;
use crate::testkit::with;

fn all(s: &mut crate::controller::Session) -> Vec<(String, i64)> {
    go(s, Intent::Open { view: View::All });
    crate::list::rows(s).iter().map(|(a, t)| (a.id.clone(), t.id)).collect()
}

#[test]
fn every_account_in_date_order_and_return_edits_right_here() {
    let mut s = sample();
    let vis = all(&mut s);
    let shown: usize = s.book.accounts.iter().filter(|a| !a.hidden).map(|a| a.txns.len()).sum();
    assert_eq!(vis.len(), shown);
    assert!(crate::list::rows(&s).windows(2).all(|w| w[0].1.date <= w[1].1.date));
    let (a, t) = vis.iter().find(|(a, _)| a == "visa").cloned().unwrap();
    go(&mut s, Intent::Edit { id: Some(t) });
    assert_eq!(
        (s.ui.view, s.ui.edit.as_ref().map(|e| e.acct.as_str()), s.ui.edit.as_ref().and_then(|e| e.id)),
        (View::All, Some(a.as_str()), Some(t))
    );
    with(&mut s, Intent::SaveEdit, &[("edit.memo", "gift"), ("edit.num", "77")]);
    let txn = s.book.acct(&a).unwrap().txn(t).unwrap();
    assert_eq!((txn.memo.as_str(), txn.num.as_str(), s.ui.view, s.ui.all.sel), ("gift", "77", View::All, Some(t)));
}

#[test]
fn ticks_delete_and_menus_act_on_the_row_in_its_own_account() {
    let mut s = sample();
    let vis = all(&mut s);
    let (a, t) = vis
        .iter()
        .find(|(a, t)| a == "visa" && s.book.acct(a).unwrap().txn(*t).unwrap().clr == Clr::No)
        .cloned()
        .unwrap();
    go(&mut s, Intent::ToggleCleared { id: t });
    assert_eq!(s.book.acct(&a).unwrap().txn(t).unwrap().clr, Clr::Cleared);
    assert_eq!(s.ui.all.sel, Some(t));

    let r = go(&mut s, Intent::ContextMenu { on: ContextTarget::Txn(t) });
    let items: Vec<String> = r.menu.unwrap().into_iter().map(|(id, _)| id).collect();
    assert!(
        items.contains(&"txn-goto".into())
            && items.contains(&"txn-delete".into())
            && !items.contains(&"txn-schedule".into())
    );
    assert!(!crate::menu::off(&s).contains(&"txn-edit".to_string()));

    let at = vis.iter().position(|x| x.1 == t).unwrap();
    go(&mut s, Intent::Menu { id: "txn-delete".into() });
    assert!(s.book.acct(&a).unwrap().txn(t).is_none());
    assert_eq!(s.ui.all.sel, Some(vis[at + 1].1), "the next row in this list is picked, whatever its account");
    assert_eq!(s.ui.view, View::All);

    go(&mut s, Intent::Menu { id: "txn-goto".into() });
    assert_eq!(
        (s.ui.view, s.ui.id.as_deref(), s.ui.reg.sel),
        (View::Account, Some(vis[at + 1].0.as_str()), Some(vis[at + 1].1))
    );
}

#[test]
fn a_closed_accounts_row_says_how_to_change_it() {
    let mut s = sample();
    let vis = all(&mut s);
    let (a, t) =
        vis.iter().find(|(a, _)| s.book.acct(a).unwrap().closed).cloned().expect("the sample has a closed account");
    go(&mut s, Intent::Edit { id: Some(t) });
    assert!(s.ui.edit.is_none());
    let name = s.book.acct(&a).unwrap().name.clone();
    assert_eq!(
        s.ui.msg.as_ref().unwrap().text,
        format!("{name} is closed. Open it and click Reopen account to make changes.")
    );
}

#[test]
fn sorts_by_account_with_dates_kept_inside_each() {
    let mut s = sample();
    all(&mut s);
    go(&mut s, Intent::Sort { col: Col::Acct });
    let v = crate::list::rows(&s);
    assert!(v.windows(2).all(|w| w[0].0.name.to_lowercase() < w[1].0.name.to_lowercase()
        || (w[0].0.id == w[1].0.id && w[0].1.date <= w[1].1.date)));
    go(&mut s, Intent::Sort { col: Col::Acct });
    assert!(crate::list::rows(&s).windows(2).all(|w| w[0].0.name.to_lowercase() >= w[1].0.name.to_lowercase()));
    assert_eq!(s.ui.reg.sort.col, Col::Date, "the register keeps its own sort");
}

#[test]
fn filters_are_its_own() {
    let mut s = sample();
    s.ui.reg.filters.status = "rec".into();
    go(&mut s, Intent::Open { view: View::All });
    assert_eq!(s.ui.all.filters.status, "any");
    s.ui.all.filters.q = "kroger".into();
    assert!(crate::list::rows(&s).iter().all(|(_, t)| t.payee.to_lowercase().contains("kroger")));
}

#[test]
fn while_a_row_is_open_for_editing_other_rows_wait() {
    let mut s = sample();
    let vis = all(&mut s);
    let open_row = |s: &crate::controller::Session| s.ui.edit.as_ref().and_then(|e| e.id);
    let (_, first) = vis.iter().find(|(a, _)| !s.book.acct(a).unwrap().closed).cloned().unwrap();
    go(&mut s, Intent::Select { id: first });
    go(&mut s, Intent::Edit { id: Some(first) });
    assert_eq!(open_row(&s), Some(first));
    let other = vis.iter().map(|(_, t)| *t).find(|&t| t != first).unwrap();
    go(&mut s, Intent::Edit { id: Some(other) });
    go(&mut s, Intent::Move { step: 1 });
    go(&mut s, Intent::Edit { id: None });
    assert_eq!((open_row(&s), s.ui.all.sel), (Some(first), Some(first)));
}

#[test]
fn with_no_transactions_it_says_where_to_type_one() {
    let mut s = sample();
    for a in &mut s.book.accounts {
        a.txns.clear();
    }
    go(&mut s, Intent::Open { view: View::All });
    assert!(super::regions(&s)
        .iter()
        .any(|(_, h)| h.contains("No transactions yet. Open an account on the left to type one in.")));
}

#[test]
fn rows_of_one_day_list_by_account_then_by_when_they_were_made() {
    let mut s = sample();
    s.ui.view = View::All;
    let proto = s.book.accounts[0].txns[0].clone();
    for a in &mut s.book.accounts {
        a.txns.clear();
    }
    let mk = |id: i64| crate::model::Txn { id, date: "2026-12-05".into(), link: None, ..proto.clone() };
    let (a0, a1) = (s.book.accounts[0].id.clone(), s.book.accounts[1].id.clone());
    s.book.accounts[1].txns.push(mk(5));
    s.book.accounts[0].txns.push(mk(30));
    s.book.accounts[0].txns.push(mk(20));
    s.book.accounts[0].txns.push(crate::model::Txn { date: "2026-12-04".into(), ..mk(90) });
    let v: Vec<(String, i64)> = crate::list::rows(&s).iter().map(|(a, t)| (a.id.clone(), t.id)).collect();
    assert_eq!(v, [(a0.clone(), 90), (a0.clone(), 20), (a0, 30), (a1, 5)]);
}
