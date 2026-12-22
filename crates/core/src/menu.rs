//! The menu bar (`BAR`), and menu-bar and right-click commands by item id. Items that don't apply right now say why.
//! Items that can't apply are greyed out (`off`) when the reason shows on screen; while a transaction is being
//! edited they stay on and say why, since the reason is easy to miss there.

use std::collections::BTreeMap;

use crate::controller::{ContextTarget, Request, Session, View, EDITING};
use crate::list;
use crate::model::Clr;
use crate::register;

/// One entry of a menu in the menu bar.
pub enum Entry {
    /// An item the core runs, in its own words, and its key as the menu bar writes it ("CmdOrCtrl+N").
    Item(MenuId, Option<&'static str>),
    /// An item under other words than its own.
    Named(MenuId, &'static str, Option<&'static str>),
    Sep,
    /// One of the system's own items.
    System(Sys),
}

impl Entry {
    /// An item's id, words and key.
    pub fn item(&self) -> Option<(MenuId, String, Option<&'static str>)> {
        match *self {
            Item(id, key) => Some((id, id.label(), key)),
            Named(id, words, key) => Some((id, words.into(), key)),
            Sep | System(_) => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Sys {
    About,
    Services,
    Hide,
    HideOthers,
    ShowAll,
    Quit,
    CloseWindow,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Fullscreen,
    Minimize,
    Maximize,
}

use Entry::{Item, Named, Sep, System};
use MenuId as M;

/// The menu bar, with Quicken 2017's menu names. src-tauri builds it from this; a browser page gets its keys.
/// Delete has no key: a bare Delete key in the menu would take it from text fields. The register handles it.
pub const BAR: &[(&str, &[Entry])] = &[
    (
        "OpenQuickLedger",
        &[
            System(Sys::About),
            Sep,
            Item(M::Settings, Some("CmdOrCtrl+,")),
            Sep,
            System(Sys::Services),
            Sep,
            System(Sys::Hide),
            System(Sys::HideOthers),
            System(Sys::ShowAll),
            Sep,
            System(Sys::Quit),
        ],
    ),
    (
        "File",
        &[
            Item(M::NewAccount, None),
            Sep,
            Item(M::Import, None),
            Item(M::ImportQuicken, None),
            Sep,
            Item(M::Print, Some("CmdOrCtrl+P")),
            Sep,
            System(Sys::CloseWindow),
        ],
    ),
    (
        "Edit",
        &[
            Item(M::Undo, Some("CmdOrCtrl+Z")),
            Item(M::Redo, Some("Shift+CmdOrCtrl+Z")),
            Sep,
            System(Sys::Cut),
            System(Sys::Copy),
            System(Sys::Paste),
            System(Sys::SelectAll),
            Sep,
            Item(M::Find, Some("CmdOrCtrl+F")),
        ],
    ),
    (
        "View",
        &[
            Item(M::ViewAll, None),
            Item(M::ViewBills, None),
            Item(M::ViewReports, None),
            Sep,
            Item(M::Details, Some("Shift+CmdOrCtrl+I")),
            Sep,
            Item(M::Look("drawer"), None),
            Item(M::Look("checkbook"), None),
            Sep,
            System(Sys::Fullscreen),
        ],
    ),
    (
        "Transactions",
        &[
            Item(M::TxnNew, Some("CmdOrCtrl+N")),
            Item(M::TxnEdit, Some("CmdOrCtrl+E")),
            Item(M::TxnDuplicate, Some("CmdOrCtrl+D")),
            Item(M::TxnDelete, None),
            Sep,
            Item(M::TxnSplit, Some("Alt+CmdOrCtrl+S")),
            Item(M::SplitAdd, Some("Shift+CmdOrCtrl+N")),
            Item(M::TxnSchedule, Some("Alt+CmdOrCtrl+N")),
            Sep,
            Item(M::ShowUnreviewed, None),
            Item(M::MarkReviewed, None),
        ],
    ),
    (
        "Accounts",
        &[Item(M::NewAccount, None), Item(M::Reconcile, Some("CmdOrCtrl+L")), Sep, Item(M::ToggleHidden, None)],
    ),
    (
        "Bills",
        &[Named(M::ViewBills, "Show Bills", None), Item(M::BillPaid, Some("CmdOrCtrl+R")), Item(M::BillNew, None)],
    ),
    (
        "Reports",
        &[
            Named(M::ViewReports, "All Reports", None),
            Sep,
            Item(M::Report("cat"), None),
            Item(M::Report("payee"), None),
            Item(M::Report("incexp"), None),
            Item(M::Report("worth"), None),
            Item(M::Report("txns"), None),
        ],
    ),
    ("Window", &[System(Sys::Minimize), System(Sys::Maximize), Sep, System(Sys::CloseWindow)]),
];

/// Every item of the bar, in order (an item in two menus comes twice): (id, key).
pub fn bar_items() -> impl Iterator<Item = (MenuId, Option<&'static str>)> {
    BAR.iter().flat_map(|(_, es)| es.iter()).filter_map(|e| e.item().map(|(id, _, key)| (id, key)))
}

/// The bar's keys for a browser page: "alt+" and "shift+" prefixes, then the key, for Cmd (or Ctrl) plus that key.
pub fn keys() -> BTreeMap<String, String> {
    bar_items()
        .filter_map(|(id, k)| {
            let k = k?;
            let pre = if k.contains("Alt+") { "alt+" } else { "" };
            let shift = if k.contains("Shift+") { "shift+" } else { "" };
            Some((format!("{pre}{shift}{}", k.rsplit('+').next()?.to_lowercase()), id.id()))
        })
        .collect()
}

/// An item id the core doesn't know: a page sent one the bar doesn't have.
const UNKNOWN: &str = "OpenQuickLedger can’t do that from here. Choose it from the menu bar again, or tell the person who set up the app.";

/// A menu-bar or right-click item. Its id (what the page sends) and its words come from `NAMES`, or, for an item
/// with a value, from `MenuId::id` and `MenuId::label`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MenuId {
    Settings,
    NewAccount,
    Import,
    ImportQuicken,
    Print,
    Undo,
    Redo,
    Find,
    ViewBills,
    ViewReports,
    ViewAll,
    Details,
    /// A look, by its id in `gate::LOOKS`. The controller sets the look before a menu command is read.
    Look(&'static str),
    ToggleHidden,
    TxnNew,
    TxnEdit,
    TxnDuplicate,
    TxnDelete,
    TxnSplit,
    SplitAdd,
    TxnSchedule,
    TxnClear,
    TxnGoto,
    ShowUnreviewed,
    MarkReviewed,
    Reconcile,
    BillPaid,
    BillNew,
    BillEnter(i64),
    BillSkip(i64),
    BillEdit(i64),
    /// A report, by its id in `reports::REPORTS`.
    Report(&'static str),
}

/// Every item without a value: its id and its words.
const NAMES: &[(MenuId, &str, &str)] = &[
    (M::Settings, "settings", "Preferences…"),
    (M::NewAccount, "new-account", "New Account…"),
    (M::Import, "import", "Import Bank File…"),
    (M::ImportQuicken, "import-quicken", "Import Quicken 2017 File…"),
    (M::Print, "print", "Print Report…"),
    (M::Undo, "undo", "Undo"),
    (M::Redo, "redo", "Redo"),
    (M::Find, "find", "Find in Register"),
    (M::ViewAll, "view-all", "All Transactions"),
    (M::ViewBills, "view-bills", "Bills"),
    (M::ViewReports, "view-reports", "Reports"),
    (M::Details, "details", "Show or Hide Details"),
    (M::ToggleHidden, "toggle-hidden", "Show or Hide Hidden Accounts"),
    (M::TxnNew, "txn-new", "New Transaction"),
    (M::TxnEdit, "txn-edit", "Edit Transaction"),
    (M::TxnDuplicate, "txn-duplicate", "Duplicate Transaction"),
    (M::TxnDelete, "txn-delete", "Delete Transaction"),
    (M::TxnSplit, "txn-split", "Show Splits…"),
    (M::SplitAdd, "split-add", "Add Split Line"),
    (M::TxnSchedule, "txn-schedule", "New Scheduled Transaction…"),
    (M::TxnClear, "txn-clear", "Mark as Cleared"),
    (M::TxnGoto, "txn-goto", "Go to Register"),
    (M::ShowUnreviewed, "show-unreviewed", "Show Not Reviewed"),
    (M::MarkReviewed, "mark-reviewed", "Mark All as Reviewed"),
    (M::Reconcile, "reconcile", "Reconcile Account…"),
    (M::BillPaid, "bill-paid", "Mark as Paid…"),
    (M::BillNew, "bill-new", "New Reminder…"),
];

impl MenuId {
    pub fn id(self) -> String {
        match self {
            M::Look(v) => format!("look-{v}"),
            M::Report(r) => format!("rep-{r}"),
            M::BillEnter(n) => format!("bill-enter:{n}"),
            M::BillSkip(n) => format!("bill-skip:{n}"),
            M::BillEdit(n) => format!("bill-edit:{n}"),
            _ => self.named().1.into(),
        }
    }

    pub fn label(self) -> String {
        let name = |t: &[(&str, &'static str, &str)], v: &str| t.iter().find(|x| x.0 == v).map(|x| x.1).unwrap();
        match self {
            M::Look(v) => format!("Look: {}", name(&crate::gate::LOOKS, v)),
            M::Report(r) => name(&crate::reports::REPORTS, r).into(),
            M::BillEnter(_) => M::BillPaid.label(),
            M::BillSkip(_) => "Skip".into(),
            M::BillEdit(_) => "Edit Series…".into(),
            _ => self.named().2.into(),
        }
    }

    fn named(self) -> &'static (MenuId, &'static str, &'static str) {
        NAMES.iter().find(|x| x.0 == self).expect("every item without a value is in NAMES")
    }

    pub fn parse(id: &str) -> Option<MenuId> {
        let n = |pre: &str| id.strip_prefix(pre).and_then(|n| n.parse::<i64>().ok());
        let known = |pre: &str, t: &[(&'static str, &str, &str)]| {
            id.strip_prefix(pre).and_then(|v| t.iter().find(|x| x.0 == v)).map(|x| x.0)
        };
        NAMES
            .iter()
            .find(|x| x.1 == id)
            .map(|x| x.0)
            .or_else(|| known("rep-", &crate::reports::REPORTS).map(M::Report))
            .or_else(|| known("look-", &crate::gate::LOOKS).map(M::Look))
            .or_else(|| n("bill-enter:").map(M::BillEnter))
            .or_else(|| n("bill-skip:").map(M::BillSkip))
            .or_else(|| n("bill-edit:").map(M::BillEdit))
    }

    /// Changes nothing in the book, so it runs while a transaction is being edited.
    fn while_editing(&self) -> bool {
        matches!(self, M::Look(_) | M::TxnSplit | M::SplitAdd | M::Details)
    }
}

/// Why the item can't run now, in plain words, or None when it can. The menu bar greys out an item for which this
/// says no, and choosing it anyway (by its key) shows the reason.
fn why_not(s: &Session, id: &MenuId) -> Option<String> {
    use MenuId::*;
    let say = |m: &str| Some(m.to_string());
    let register = || match s.cur() {
        Some(a) if s.ui.view == View::Account && a.closed => Some(list::closed_note(s, a)),
        Some(_) if s.ui.view == View::Account => None,
        _ => say("Open an account’s register first: click it on the left."),
    };
    let picked = || {
        if s.ui.view != View::All {
            if let Some(why) = register() {
                return Some(why);
            }
        }
        match list::picked_shown(s) {
            None => say("Click a transaction first."),
            Some((ai, _)) if s.ui.view == View::All && s.book.accounts[ai].closed => {
                Some(list::closed_note(s, &s.book.accounts[ai]))
            }
            Some(_) => None,
        }
    };
    match id {
        Undo if !s.can_step(true) => say("Nothing to undo."),
        Redo if !s.can_step(false) => say("Nothing to redo."),
        Find if !matches!(s.ui.view, View::Account | View::All) => say("Open an account’s register to search it."),
        Details if s.ui.view != View::Account || s.cur().is_none() => {
            say("Open an account’s register to see a transaction’s details.")
        }
        TxnNew | TxnSchedule | Reconcile => register(),
        ShowUnreviewed | MarkReviewed => register().or_else(|| {
            let none = !s.cur().is_some_and(|a| a.txns.iter().any(|t| t.unrev.is_some()));
            if none {
                say("Everything from the bank has been reviewed.")
            } else {
                None
            }
        }),
        TxnEdit | TxnDuplicate | TxnDelete | TxnClear => picked(),
        TxnSplit | SplitAdd if s.ui.edit.is_none() => picked(),
        TxnGoto if s.ui.view != View::All || s.list().sel.is_none() => say("Click a transaction first."),
        Print if s.ui.view != View::Reports || s.ui.rep.id.is_none() => say("Open a report first, then print it."),
        BillPaid if s.ui.view != View::Bills => say("Open Bills first, then choose the bill to mark as paid."),
        BillPaid if s.book.reminders.is_empty() => say("No bills are waiting."),
        _ => None,
    }
}

/// The menu-bar items to grey out now.
pub fn off(s: &Session) -> Vec<String> {
    let on = |id: &MenuId| -> bool {
        if s.ui.gate.is_some() || s.ui.form.is_some() {
            return matches!(id, M::Look(_));
        }
        if s.ui.split.is_some() {
            return matches!(id, M::Look(_) | M::SplitAdd);
        }
        if s.ui.edit.is_some() && !matches!(id, MenuId::Undo | MenuId::Redo) {
            return true;
        }
        why_not(s, id).is_none()
    };
    let mut ids: Vec<MenuId> = vec![];
    for (id, _) in bar_items() {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids.into_iter().filter(|id| !on(id)).map(MenuId::id).collect()
}

pub fn command(s: &mut Session, id: &str, req: &Request) {
    use MenuId::*;
    let Some(id) = MenuId::parse(id) else { return s.say_plain(UNKNOWN) };
    if s.ui.split.is_some() {
        if id == SplitAdd {
            register::add_split_line(s);
        }
        return;
    }
    if !id.while_editing() && s.ui.edit.is_some() {
        return s.say_plain(EDITING);
    }
    if let Some(why) = why_not(s, &id) {
        return s.say_plain(&why);
    }
    let sel = s.list().sel;
    match id {
        Settings => _ = s.show(View::Settings),
        ViewBills => _ = s.show(View::Bills),
        ViewReports => _ = s.show(View::Reports),
        ViewAll => _ = s.show(View::All),
        ToggleHidden => s.ui.show_hidden = !s.ui.show_hidden,
        Details => register::toggle_details(s),
        ImportQuicken => s.reply().pick_quicken = true,
        NewAccount => crate::forms::open(s, crate::forms::FormKind::NewAccount { for_setup: false }),
        Import => crate::import::help(s),
        Reconcile => crate::reconcile::start(s),
        Undo => s.step(true),
        Redo => s.step(false),
        Find => s.focus("[name=\"filter.q\"]", true),
        Print => s.reply().print = true,
        Report(r) => crate::reports::open(s, r),
        BillNew | BillPaid | BillEnter(_) | BillSkip(_) | BillEdit(_) => crate::bills::command(s, &id, req),
        TxnNew => register::start_edit(s, None),
        TxnEdit => register::start_edit(s, sel),
        TxnDuplicate => register::duplicate_selected(s),
        TxnDelete => register::delete_selected(s),
        TxnClear => register::toggle_cleared(s, sel.unwrap()),
        TxnSplit | SplitAdd => {
            let id = if s.ui.edit.is_some() { None } else { sel };
            register::handle(s, &crate::controller::Intent::OpenSplit { id }, req);
        }
        TxnGoto => crate::all::open_in_register(s, sel.unwrap()),
        ShowUnreviewed => register::show_downloads(s, "unrev"),
        MarkReviewed => register::mark_reviewed(s, None),
        TxnSchedule => {
            let t = list::picked_shown(s).and_then(|(ai, id)| s.book.accounts[ai].txn(id)).cloned();
            crate::bills::new_reminder(s, t);
        }
        Look(_) => {}
    }
}

/// Right-click: selects what was clicked and answers with its menu, in Quicken 2017's words.
pub fn context(s: &mut Session, on: &ContextTarget) {
    let item = |m: MenuId| (m.id(), m.label());
    let sep = || (String::new(), String::new());
    let items = match on {
        ContextTarget::Txn(id) => {
            if s.ui.edit.is_some() || !matches!(s.ui.view, View::Account | View::All) {
                return;
            }
            let Some(t) = list::account_of(s, *id).and_then(|ai| s.book.accounts[ai].txn(*id)) else { return };
            let clr = t.clr;
            s.list_mut().sel = Some(*id);
            s.focus_row();
            let all = s.ui.view == View::All;
            let mut v = vec![item(M::TxnEdit), item(M::TxnDuplicate), item(M::TxnDelete), sep(), item(M::TxnSplit)];
            if !all {
                v.push(item(M::TxnSchedule));
            }
            match clr {
                Clr::Reconciled => {}
                Clr::No => v.extend([sep(), item(M::TxnClear)]),
                Clr::Cleared => v.extend([sep(), (M::TxnClear.id(), "Mark as Uncleared".into())]),
            }
            if all {
                v.extend([sep(), item(M::TxnGoto)]);
            }
            v
        }
        ContextTarget::Account(id) => {
            if s.book.acct(id).is_none() || !s.open_account(Some(id)) {
                return;
            }
            vec![item(M::TxnNew), item(M::Reconcile), item(M::Import), sep(), item(M::NewAccount)]
        }
        ContextTarget::Bill(rid) => vec![item(M::BillEnter(*rid)), item(M::BillSkip(*rid)), item(M::BillEdit(*rid))],
    };
    s.reply().menu = Some(items);
}

#[cfg(test)]
mod tests;
