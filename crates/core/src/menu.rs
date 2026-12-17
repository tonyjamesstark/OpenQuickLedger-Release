//! Menu-bar and right-click commands, by item id (src-tauri/src/menu.rs). Items that don't apply right now say why.
//! Items that can't apply are greyed out (`off`) when the reason shows on screen; while a transaction is being
//! edited they stay on and say why, since the reason is easy to miss there.

use std::collections::BTreeMap;

use crate::controller::{ContextTarget, Request, Session, View, EDITING};
use crate::register;

/// "alt+" and "shift+" prefixes, then the key, for Cmd (or Ctrl) plus that key. Matches the accelerators in menu.rs.
const KEYS: [(&str, &str); 14] = [(",", "settings"), ("p", "print"), ("z", "undo"), ("shift+z", "redo"), ("f", "find"),
    ("n", "txn-new"), ("e", "txn-edit"), ("d", "txn-duplicate"), ("alt+s", "txn-split"), ("shift+n", "split-add"),
    ("alt+n", "txn-schedule"), ("l", "reconcile"), ("r", "bill-paid"), ("shift+i", "details")];

pub fn keys() -> BTreeMap<String, String> {
    KEYS.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// Commands that change nothing in the book, so they run while a transaction is being edited.
const WHILE_EDITING: [&str; 5] = ["look-drawer", "look-checkbook", "txn-split", "split-add", "details"];

/// An item id the core doesn't know: the menu bar (src-tauri/src/menu.rs) and this file disagree.
const UNKNOWN: &str = "OpenQuickLedger can’t do that from here. Choose it from the menu bar again, or tell the person who set up the app.";

/// Every menu-bar item with an id, as src-tauri/src/menu.rs builds them.
pub const ITEMS: [&str; 32] = ["settings", "new-account", "import", "import-quicken", "print", "undo", "redo", "find",
    "view-bills", "view-reports", "details", "look-drawer", "look-checkbook", "txn-new", "txn-edit", "txn-duplicate",
    "txn-delete", "txn-split", "split-add", "txn-schedule", "show-unreviewed", "mark-reviewed", "reconcile",
    "toggle-hidden", "bill-paid", "bill-new", "rep-cat", "rep-payee", "rep-incexp", "rep-worth", "rep-txns", "view-all"];

/// The menu-bar items to grey out now.
pub fn off(s: &Session) -> Vec<String> {
    let looks = |id: &str| id.starts_with("look-");
    let on = |id: &str| -> bool {
        if s.ui.gate.is_some() || s.ui.form.is_some() {
            return looks(id);
        }
        if s.ui.split.is_some() {
            return looks(id) || id == "split-add";
        }
        if s.ui.edit.is_some() && !matches!(id, "undo" | "redo") {
            return true;
        }
        let acct = s.cur().filter(|a| s.ui.view == View::Account && !a.closed);
        let in_all = s.ui.view == View::All && s.ui.sel == s.ui.all_sel;
        let picked = s.cur().filter(|a| !a.closed && (acct.is_some() || in_all))
            .is_some_and(|a| s.ui.sel.is_some_and(|id| a.txn(id).is_some()));
        match id {
            "undo" => s.can_step(true),
            "redo" => s.can_step(false),
            "find" => matches!(s.ui.view, View::Account | View::All),
            "details" => s.ui.view == View::Account && s.cur().is_some(),
            "txn-new" | "txn-schedule" | "reconcile" => acct.is_some(),
            "txn-edit" | "txn-duplicate" | "txn-delete" | "txn-split" | "split-add" => picked,
            "show-unreviewed" | "mark-reviewed" => acct.is_some_and(|a| a.txns.iter().any(|t| t.unrev.is_some())),
            "print" => s.ui.view == View::Reports && s.ui.rep.id.is_some(),
            "bill-paid" => s.ui.view == View::Bills && !s.book.reminders.is_empty(),
            _ => true,
        }
    };
    ITEMS.iter().filter(|id| !on(id)).map(|id| id.to_string()).collect()
}

pub fn command(s: &mut Session, id: &str, req: &Request) {
    if s.ui.split.is_some() {
        if id == "split-add" {
            register::add_split_line(s);
        }
        return;
    }
    if !WHILE_EDITING.contains(&id) && s.ui.edit.is_some() {
        return s.say_plain(EDITING);
    }
    if crate::bills::command(s, id, req) || crate::reports::command(s, id) {
        return;
    }
    match id {
        "settings" => show(s, View::Settings),
        "view-bills" => show(s, View::Bills),
        "view-reports" => show(s, View::Reports),
        "view-all" => show(s, View::All),
        "toggle-hidden" => s.ui.show_hidden = !s.ui.show_hidden,
        "details" => register::toggle_details(s),
        "import-quicken" => s.reply().pick_quicken = true,
        "new-account" => crate::forms::open(s, crate::forms::FormKind::NewAccount { for_setup: false }),
        "import" => crate::import::help(s),
        "reconcile" => crate::reconcile::start(s),
        "undo" => s.step(true),
        "redo" => s.step(false),
        "find" => {
            if matches!(s.ui.view, View::Account | View::All) {
                s.focus("[name=\"filter.q\"]", true);
            } else {
                s.say_plain("Open an account’s register to search it.");
            }
        }
        "txn-new" => {
            if in_register(s) {
                register::start_edit(s, None);
            }
        }
        "txn-edit" => {
            if picked(s) {
                let sel = s.ui.sel;
                register::start_edit(s, sel);
            }
        }
        "txn-duplicate" => {
            if picked(s) {
                register::duplicate_selected(s);
            }
        }
        "txn-delete" => {
            if picked(s) {
                register::delete_selected(s);
            }
        }
        "txn-clear" => {
            if picked(s) {
                let sel = s.ui.sel.unwrap();
                register::toggle_cleared(s, sel);
            }
        }
        "txn-split" | "split-add" => {
            if s.ui.edit.is_some() {
                register::handle(s, &crate::controller::Intent::OpenSplit { id: None }, req);
            } else if picked(s) {
                let id = s.ui.sel;
                register::handle(s, &crate::controller::Intent::OpenSplit { id }, req);
            }
        }
        "txn-goto" => {
            if let Some(id) = s.ui.sel.filter(|_| s.ui.view == View::All) {
                crate::all::open_in_register(s, id);
            }
        }
        "show-unreviewed" => {
            if in_register(s) {
                register::show_downloads(s, "unrev");
            }
        }
        "mark-reviewed" => {
            if in_register(s) {
                register::mark_reviewed(s, None);
            }
        }
        "txn-schedule" => {
            if in_register(s) {
                let t = s.ui.sel.and_then(|id| s.cur().and_then(|a| a.txn(id))).cloned();
                crate::bills::new_reminder(s, t);
            }
        }
        _ => s.say_plain(UNKNOWN),
    }
}

fn show(s: &mut Session, view: View) {
    s.ui.view = view;
    s.ui.msg = None;
}

fn in_register(s: &mut Session) -> bool {
    match s.cur() {
        Some(a) if s.ui.view == View::Account => {
            if a.closed {
                s.say_plain("This account is closed. Click Reopen account above to make changes.");
                return false;
            }
            true
        }
        _ => {
            s.say_plain("Open an account’s register first: click it on the left.");
            false
        }
    }
}

fn picked(s: &mut Session) -> bool {
    if s.ui.view == View::All {
        let a = s.cur().filter(|a| s.ui.sel.is_some() && s.ui.sel == s.ui.all_sel && s.ui.sel.is_some_and(|id| a.txn(id).is_some()));
        return match a {
            None => {
                s.say_plain("Click a transaction first.");
                false
            }
            Some(a) if a.closed => {
                let name = a.name.clone();
                s.say_plain(&format!("{name} is closed. Open it and click Reopen account to make changes."));
                false
            }
            Some(_) => true,
        };
    }
    if !in_register(s) {
        return false;
    }
    let sel = s.ui.sel;
    if sel.is_none_or(|id| s.cur().unwrap().txn(id).is_none()) {
        s.say_plain("Click a transaction first.");
        return false;
    }
    true
}

/// Right-click: selects what was clicked and answers with its menu, in Quicken 2017's words.
pub fn context(s: &mut Session, on: &ContextTarget) {
    let item = |id: &str, text: &str| (id.to_string(), text.to_string());
    let sep = || (String::new(), String::new());
    let items = match on {
        ContextTarget::Txn(id) => {
            if s.ui.edit.is_some() || !matches!(s.ui.view, View::Account | View::All) {
                return;
            }
            let Some(t) = s.cur().and_then(|a| a.txn(*id)) else { return };
            let clr = t.clr.clone();
            s.ui.sel = Some(*id);
            s.focus_row();
            let mut v = vec![item("txn-edit", "Edit Transaction"), item("txn-duplicate", "Duplicate Transaction"),
                item("txn-delete", "Delete Transaction"), sep(), item("txn-split", "Show Splits…"),
                item("txn-schedule", "New Scheduled Transaction…")];
            if clr != "R" {
                v.push(sep());
                v.push(item("txn-clear", if clr.is_empty() { "Mark as Cleared" } else { "Mark as Uncleared" }));
            }
            if s.ui.view == View::All {
                v.retain(|(id, _)| id != "txn-schedule");
                v.push(sep());
                v.push(item("txn-goto", "Go to Register"));
            }
            v
        }
        ContextTarget::Account(id) => {
            if s.blocked_by_edit() || s.book.acct(id).is_none() {
                return;
            }
            register::open_account(s, id);
            vec![item("txn-new", "New Transaction"), item("reconcile", "Reconcile Account…"),
                item("import", "Import Bank File…"), sep(), item("new-account", "New Account…")]
        }
        ContextTarget::Bill(rid) => vec![item(&format!("bill-enter:{rid}"), "Mark as Paid…"),
            item(&format!("bill-skip:{rid}"), "Skip"), item(&format!("bill-edit:{rid}"), "Edit Series…")],
    };
    s.reply().menu = Some(items);
}

#[cfg(test)]
mod tests {
    use crate::controller::tests::{go, sample};
    use crate::controller::{ContextTarget, Intent};

    #[test]
    fn a_reconciled_row_has_no_cleared_item() {
        let mut s = sample();
        let id = s.cur().unwrap().txns.iter().find(|t| t.clr == "R").unwrap().id;
        let r = go(&mut s, Intent::ContextMenu { on: ContextTarget::Txn(id) });
        let menu = r.menu.unwrap();
        assert!(menu.iter().all(|(id, _)| id != "txn-clear"));
        assert_eq!(s.ui.sel, Some(id));
    }

    #[test]
    fn the_core_knows_every_item_in_the_menu_bar() {
        let src = include_str!("../../../src-tauri/src/menu.rs");
        let mut bar: Vec<&str> = src.split("(\"").skip(1).filter_map(|x| x.split('"').next())
            .filter(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_lowercase() || c == '-')).collect();
        bar.sort();
        bar.dedup();
        let mut core = super::ITEMS.to_vec();
        core.sort();
        assert_eq!(bar, core);
    }

    #[test]
    fn items_grey_out_only_when_they_cant_apply() {
        let mut s = crate::controller::Session::new(Box::new(crate::controller::tests::Mem(None)));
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
        assert!(ids.contains(&s.ui.sel.unwrap()));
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
        assert_eq!(s.ui.msg.as_ref().unwrap().text, "Credit Union Checking is closed. Open it and click Reopen account to make changes.");
    }
}
