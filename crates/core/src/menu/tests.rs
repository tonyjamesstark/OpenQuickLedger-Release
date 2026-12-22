use crate::controller::{ContextTarget, Intent};
use crate::model::Clr;
use crate::testkit::{go, sample, with};

#[test]
fn a_reconciled_row_has_no_cleared_item() {
    let mut s = sample();
    let id = s.cur().unwrap().txns.iter().find(|t| t.clr == Clr::Reconciled).unwrap().id;
    let r = go(&mut s, Intent::ContextMenu { on: ContextTarget::Txn(id) });
    let menu = r.menu.unwrap();
    assert!(menu.iter().all(|(id, _)| id != "txn-clear"));
    assert_eq!(s.ui.reg.sel, Some(id));
}

#[test]
fn every_item_is_read_back_from_its_id_and_the_core_reads_every_key() {
    use super::MenuId as M;
    let valued = [M::Look("checkbook"), M::Report("worth"), M::BillEnter(7), M::BillSkip(7), M::BillEdit(7)];
    let all = super::NAMES.iter().map(|n| n.0).chain(valued).chain(super::bar_items().map(|(id, _)| id));
    for m in all {
        assert_eq!(M::parse(&m.id()), Some(m), "{m:?}");
    }
    assert_eq!(M::parse("rep-horoscope"), None);
    let keys = super::keys();
    assert_eq!(keys.len(), super::bar_items().filter(|(_, k)| k.is_some()).count(), "no two items share a key");
    assert_eq!(keys["alt+s"], "txn-split");
    assert_eq!(keys["shift+z"], "redo");
    assert_eq!(keys[","], "settings");
}

#[test]
fn items_grey_out_only_when_they_cant_apply() {
    let mut s = crate::controller::Session::new(Box::new(crate::testkit::Mem(None)));
    let r = go(&mut s, Intent::Boot { sample: true, hash: String::new() });
    let has = |off: &[String], id: &str| off.iter().any(|x| x == id);
    let off = r.menu_off.expect("sent at boot");
    for id in ["undo", "redo", "txn-edit", "txn-delete", "print", "bill-paid"] {
        assert!(has(&off, id), "{id} is off with nothing picked and nothing done");
    }
    for id in ["txn-new", "reconcile", "find", "details", "settings", "import-quicken", "view-all"] {
        assert!(!has(&off, id), "{id} is on in a register");
    }
    let id = s.cur().unwrap().txns[0].id;
    let off = go(&mut s, Intent::Select { id }).menu_off.unwrap();
    assert!(!has(&off, "txn-edit") && has(&off, "undo"));
    assert!(go(&mut s, Intent::Move { step: 1 }).menu_off.is_none(), "unchanged, not sent");
    let off = go(&mut s, Intent::Edit { id: Some(id) }).menu_off.unwrap();
    assert!(!has(&off, "txn-new") && !has(&off, "print"), "while editing, items stay on and say why");
    go(&mut s, Intent::CancelEdit);
    let off = go(&mut s, Intent::OpenSplit { id: Some(id) }).menu_off.unwrap();
    assert!(has(&off, "txn-edit") && !has(&off, "split-add"), "the split window leaves only Add Split Line");
    let off = go(&mut s, Intent::SplitCancel).menu_off.unwrap();
    assert!(!has(&off, "txn-edit"), "back on when the split window closes");
    go(&mut s, Intent::CancelEdit);
    go(&mut s, Intent::Open { view: crate::controller::View::Reports });
    let off = super::off(&s);
    assert!(has(&off, "print") && has(&off, "txn-new"));
    go(&mut s, Intent::Menu { id: "rep-cat".into() });
    assert!(!has(&super::off(&s), "print"));
}

#[test]
fn a_greyed_out_item_chosen_by_its_key_changes_nothing_and_says_why() {
    type Setup = fn(&mut crate::controller::Session);
    let places: [(&str, Setup); 5] = [
        ("register", |_| {}),
        ("all", |s| {
            go(s, Intent::Open { view: crate::controller::View::All });
        }),
        ("reports", |s| {
            go(s, Intent::Open { view: crate::controller::View::Reports });
        }),
        ("bills", |s| {
            go(s, Intent::Open { view: crate::controller::View::Bills });
        }),
        ("closed", |s| {
            go(s, Intent::OpenAccount { id: "cu".into() });
        }),
    ];
    for (place, setup) in places {
        let mut s = sample();
        setup(&mut s);
        for id in super::off(&s) {
            let mut s = sample();
            setup(&mut s);
            s.ui.msg = None;
            let (book, view) = (s.book.to_json(), s.ui.view);
            menu(&mut s, &id);
            assert_eq!((s.book.to_json() == book, s.ui.view), (true, view), "{place}: {id}");
            assert!(s.ui.msg.is_some() && s.ui.form.is_none() && s.ui.edit.is_none(), "{place}: {id} says why");
        }
    }
}

#[test]
fn edit_needs_a_selection() {
    let mut s = sample();
    go(&mut s, Intent::Menu { id: "txn-edit".into() });
    assert_eq!(s.ui.msg.as_ref().unwrap().text, "Click a transaction first.");
}

fn menu(s: &mut crate::controller::Session, id: &str) {
    go(s, Intent::Menu { id: id.into() });
}

#[test]
fn the_downloads_items_show_and_clear_whats_new_from_the_bank() {
    let mut s = sample();
    let ids: Vec<i64> = s.cur().unwrap().txns.iter().rev().take(2).map(|t| t.id).collect();
    let ai = s.cur_index().unwrap();
    for t in s.book.accounts[ai].txns.iter_mut().filter(|t| ids.contains(&t.id)) {
        t.unrev = Some("new".into());
    }
    menu(&mut s, "show-unreviewed");
    assert!(ids.contains(&s.ui.reg.sel.unwrap()));
    menu(&mut s, "mark-reviewed");
    assert!(s.cur().unwrap().txns.iter().all(|t| t.unrev.is_none()));
}

#[test]
fn an_item_the_core_doesnt_know_says_so_plainly() {
    let mut s = sample();
    menu(&mut s, "make-coffee");
    assert!(s.ui.msg.as_ref().unwrap().text.starts_with("OpenQuickLedger can’t do that from here."));
}

#[test]
fn split_add_adds_a_line_while_the_split_window_is_open() {
    let mut s = sample();
    go(&mut s, Intent::Edit { id: None });
    go(&mut s, Intent::OpenSplit { id: None });
    let n = s.ui.split.as_ref().unwrap().lines.len();
    menu(&mut s, "split-add");
    assert_eq!(s.ui.split.as_ref().unwrap().lines.len(), n + 1);
}

#[test]
fn in_all_transactions_edit_needs_a_picked_row_in_an_open_account() {
    let mut s = sample();
    go(&mut s, Intent::Open { view: crate::controller::View::All });
    menu(&mut s, "txn-edit");
    assert_eq!(s.ui.msg.as_ref().unwrap().text, "Click a transaction first.");
    let id = s.book.acct("cu").unwrap().txns[0].id;
    go(&mut s, Intent::Select { id });
    menu(&mut s, "txn-edit");
    assert!(s.ui.edit.is_none());
    assert_eq!(
        s.ui.msg.as_ref().unwrap().text,
        "Credit Union Checking is closed. Open it and click Reopen account to make changes."
    );
}

fn out_row(s: &crate::controller::Session) -> i64 {
    s.cur().unwrap().txns.iter().find(|t| t.clr == Clr::Reconciled && t.amt < 0).unwrap().id
}

#[test]
fn a_row_the_filters_hide_is_not_acted_on_by_the_menu_bar() {
    let mut s = sample();
    let id = out_row(&s);
    let n = s.cur().unwrap().txns.len();
    go(&mut s, Intent::Select { id });
    with(&mut s, Intent::Filter { key: "type".into() }, &[("filter.type", "in")]);
    assert!(super::off(&s).contains(&"txn-delete".to_string()));
    for item in ["txn-delete", "txn-duplicate", "txn-edit", "txn-clear", "txn-split"] {
        menu(&mut s, item);
        assert_eq!(s.cur().unwrap().txns.len(), n, "{item}");
        assert!(s.ui.edit.is_none() && s.ui.split.is_none(), "{item}");
        assert_eq!(s.ui.msg.as_ref().unwrap().text, "Click a transaction first.", "{item}");
    }
    go(&mut s, Intent::Delete);
    assert_eq!(s.cur().unwrap().txns.len(), n);
    with(&mut s, Intent::Filter { key: "type".into() }, &[("filter.type", "all")]);
    assert!(!super::off(&s).contains(&"txn-delete".to_string()));
    menu(&mut s, "txn-delete");
    assert_eq!(s.cur().unwrap().txns.len(), n - 1);
}

#[test]
fn in_all_transactions_a_hidden_row_is_not_acted_on_either() {
    let mut s = sample();
    let id = out_row(&s);
    let n = s.cur().unwrap().txns.len();
    go(&mut s, Intent::Open { view: crate::controller::View::All });
    go(&mut s, Intent::Select { id });
    with(&mut s, Intent::Filter { key: "type".into() }, &[("filter.type", "in")]);
    assert!(super::off(&s).contains(&"txn-delete".to_string()));
    menu(&mut s, "txn-delete");
    assert_eq!(s.cur().map_or(n, |a| a.txns.len()), n);
    assert!(s.book.accounts.iter().any(|a| a.txn(id).is_some()));
}
