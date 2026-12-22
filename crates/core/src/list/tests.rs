use crate::controller::{Col, Intent, View};
use crate::testkit::{go, sample, with};

#[test]
fn undo_that_takes_away_the_picked_row_picks_the_next_in_all_but_none_in_the_register() {
    for view in [View::All, View::Account] {
        let mut s = sample();
        go(&mut s, Intent::Open { view });
        let id = super::rows(&s).iter().find(|(a, _)| !a.closed).unwrap().1.id;
        go(&mut s, Intent::Select { id });
        go(&mut s, Intent::Duplicate);
        let copy = s.list().sel.unwrap();
        assert_ne!(copy, id);
        go(&mut s, Intent::Undo);
        let sel = s.list().sel;
        if view == View::All {
            assert!(sel.is_some_and(|x| x != copy && super::owner(&s, x).is_some()), "{sel:?}");
        } else {
            assert_eq!(sel, None);
        }
    }
}

fn both(f: impl Fn(&mut crate::controller::Session)) {
    for view in [View::Account, View::All] {
        let mut s = sample();
        go(&mut s, Intent::Open { view });
        f(&mut s);
    }
}

#[test]
fn select_and_move_walk_the_rows_in_either_scope() {
    both(|s| {
        let ids = super::ids(s);
        go(s, Intent::Move { step: 1 });
        assert_eq!(s.list().sel, Some(ids[0]));
        go(s, Intent::Move { step: 1 });
        assert_eq!(s.list().sel, Some(ids[1]));
        go(s, Intent::Select { id: ids[3] });
        go(s, Intent::Move { step: -1 });
        assert_eq!(s.list().sel, Some(ids[2]));
        go(s, Intent::Move { step: -100 });
        assert_eq!(s.list().sel, Some(ids[0]));
    });
}

#[test]
fn filters_and_sort_belong_to_the_scope_and_reset_clears_them() {
    both(|s| {
        let all = super::ids(s).len();
        with(s, Intent::Filter { key: "q".into() }, &[("filter.q", "kroger")]);
        assert!(super::ids(s).len() < all);
        assert_eq!(s.list().filters.q, "kroger");
        go(s, Intent::ClearSearch);
        assert_eq!(super::ids(s).len(), all);
        go(s, Intent::Sort { col: Col::Payee });
        assert_eq!(s.list().sort.col, Col::Payee);
        with(s, Intent::Filter { key: "status".into() }, &[("filter.status", "rec")]);
        go(s, Intent::ResetFilters);
        assert!(!s.list().filters.active());
    });
}

#[test]
fn only_the_columns_a_screen_has_sort() {
    let mut s = sample();
    go(&mut s, Intent::Sort { col: Col::Acct });
    assert_eq!(s.ui.reg.sort.col, Col::Date, "the register has no Account column");
    go(&mut s, Intent::Open { view: View::All });
    go(&mut s, Intent::Sort { col: Col::Num });
    assert_eq!(s.ui.all.sort.col, Col::Date, "All has no Check # column");
    go(&mut s, Intent::Sort { col: Col::Acct });
    assert_eq!(s.ui.all.sort.col, Col::Acct);
}

#[test]
fn after_the_picked_row_is_deleted_the_next_row_in_the_list_is_picked_else_the_one_before() {
    both(|s| {
        let plain = |s: &crate::controller::Session, id: i64| {
            super::rows(s).iter().any(|(a, t)| t.id == id && !a.closed && t.link.is_none() && t.split.is_none())
        };
        let ids = super::ids(s);
        let i = (0..ids.len() - 1).find(|&i| plain(s, ids[i])).unwrap();
        go(s, Intent::Select { id: ids[i] });
        go(s, Intent::Delete);
        assert_eq!(s.list().sel, Some(ids[i + 1]));
        let ids = super::ids(s);
        let last = *ids.iter().rev().find(|&&id| plain(s, id)).unwrap();
        let at = ids.iter().position(|&x| x == last).unwrap();
        go(s, Intent::Select { id: last });
        go(s, Intent::Delete);
        assert_eq!(s.list().sel, ids.get(at + 1).or(ids.get(at - 1)).copied());
    });
}

#[test]
fn what_all_picks_is_not_the_registers_and_an_edit_keeps_its_own_account() {
    let mut s = sample();
    let (reg_acct, reg_sel) = (s.ui.id.clone(), s.ui.reg.sel);
    go(&mut s, Intent::Open { view: View::All });
    let (a, t) = super::rows(&s)
        .iter()
        .find(|(a, t)| !a.closed && t.split.is_none() && Some(&a.id) != reg_acct.as_ref())
        .map(|(a, t)| (a.id.clone(), t.id))
        .unwrap();
    go(&mut s, Intent::Select { id: t });
    let r = go(&mut s, Intent::Edit { id: Some(t) });
    assert_eq!((&s.ui.id, s.ui.reg.sel), (&reg_acct, reg_sel), "the register is as it was");
    assert_eq!(s.ui.edit.as_ref().map(|e| e.acct.as_str()), Some(a.as_str()));
    let cats = r.regions.iter().find(|(k, _)| k == "cat-list").map(|(_, h)| h.as_str()).unwrap_or_default();
    let name = &s.book.acct(&a).unwrap().name;
    assert!(!cats.contains(&format!("Transfer: {name}\"")), "a transfer can't name its own account");
}
