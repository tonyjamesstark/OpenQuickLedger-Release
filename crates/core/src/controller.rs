//! The controller: a `Session` holds the book and the interface state, takes one `Request` per user action, and
//! answers with a `Reply` that says what the page must change. docs/adr/0002-mvc-in-rust.md.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::model::{Book, Filters, LoadError};

/// Where the book is kept between runs: book.json in the app, memory in the dev server.
/// Where the book is kept (crates/store in the app, memory in the dev server and tests). The defaults suit a store
/// that is never locked.
pub trait Store: Send {
    fn open(&mut self) -> Result<Opened, String>;
    fn save(&mut self, json: &str) -> Result<(), String>;
    /// Opens a locked book with the password or the (normalized) recovery key; returns the saved book.
    fn unlock(&mut self, _secret: Secret) -> Result<String, Refused> {
        Err(Refused::Failed("nothing is locked".into()))
    }
    /// Lets this (normalized) recovery key open the book from now on.
    fn set_recovery(&mut self, _key: &str) -> Result<(), String> {
        Ok(())
    }
    /// Some: the book opens only with this password (or the recovery key). None: it opens without asking.
    fn set_password(&mut self, _pw: Option<&str>) -> Result<(), String> {
        Ok(())
    }
    /// After the recovery key opened it on a Mac without the key: keep the key on this Mac again.
    fn remember(&mut self) -> Result<(), String> {
        Ok(())
    }
}

pub enum Opened {
    /// Nothing saved yet.
    Fresh,
    Book(String),
    Locked(Lock),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lock {
    /// The password is on.
    Password,
    /// The key isn't on this Mac (a new Mac, a restored one); the recovery key opens it.
    NoKey,
}

pub enum Secret<'a> {
    Password(&'a str),
    Recovery(&'a str),
}

#[derive(Debug, PartialEq)]
pub enum Refused {
    Wrong,
    NoRecoveryKey,
    Failed(String),
}

/// One user action, as the page sends it.
#[derive(Deserialize, Debug, Default)]
pub struct Request {
    pub intent: Intent,
    /// Every named control in the page and its current value.
    #[serde(default)]
    pub fields: BTreeMap<String, String>,
    /// The page's local date, ISO.
    #[serde(default)]
    pub today: String,
    /// The name of the control that has focus, if any.
    #[serde(default)]
    pub active: Option<String>,
    /// The page's look (File Drawer or Checkbook), which the page keeps.
    #[serde(default)]
    pub look: Option<String>,
}

#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, Default)]
pub enum Intent {
    /// The page has loaded. `sample` is index.html?sample; `hash` is the URL's #part.
    Boot { sample: bool, hash: String },
    /// Nothing changed; re-render (after a focus or a native dialog).
    #[default]
    Refresh,
    /// A menu-bar or right-click item, by id (src-tauri/src/menu.rs, `menu::KEYS`).
    Menu { id: String },
    /// Right-click on something that has a menu.
    ContextMenu { on: ContextTarget },
    Open { view: View },
    OpenAccount { id: String },
    ToggleHidden,
    /// Shows or hides the details panel beside the register (Quicken's Inspector, Shift-Cmd-I).
    ToggleDetails,
    /// A column header was clicked: sort by it, or flip the order when it already sorts.
    Sort { col: String },
    Select { id: i64 },
    Move { step: i64 },
    /// Start editing a transaction, or a new one when `id` is None.
    Edit { id: Option<i64> },
    SaveEdit,
    CancelEdit,
    /// The payee was chosen in a new transaction: fill in the rest from the last one.
    PayeeChosen,
    /// A Quicken date key pressed in a date field.
    DateKey { key: String, field: String },
    ToggleCleared { id: i64 },
    Unreconcile { id: i64 },
    Delete,
    Duplicate,
    Undo,
    Redo,
    Filter { key: String },
    ResetFilters,
    ClearSearch,
    Reopen,
    OpenSplit { id: Option<i64> },
    SplitChanged,
    SplitAddLine,
    SplitRemoveLine { n: usize },
    SplitAdjust,
    SplitDone,
    SplitCancel,
    /// Mark one transaction from the bank as reviewed, or all of them in this account.
    Review { id: Option<i64> },
    ShowUnreviewed,
    /* Bills */
    BillEnter { id: i64 },
    BillSkip { id: i64 },
    BillEdit { id: i64 },
    BillNew,
    /// Show in register, for a bill already paid (an `Entered` id).
    BillGoto { id: i64 },
    BillDelete,
    /// All Transactions: open this transaction's register at it.
    GoTo { id: i64 },
    /* Reports */
    RepOpen { id: String },
    RepList,
    RepBack,
    /// A summary line: its transactions. `kind` is parent, cat or payee.
    RepDrill { kind: String, value: String },
    RepPrint,
    /// A report setting changed: `rep.<key>` holds its value.
    RepSet { key: String },
    /* Reconcile */
    RecTick { id: i64 },
    /// Arrow keys in the Clr list: focus this row's tick.
    RecFocus { id: i64 },
    RecFinish,
    RecLater,
    RecAdd,
    RecEdit { id: i64 },
    RecStatement,
    RecAdjust,
    /* the dialog form (#form-dlg) */
    FormSubmit,
    FormCancel,
    /// A control in the form changed: redraw it (the kind of account changes the balance wording).
    FormChanged,
    /* the gate (#gate): first-run setup, password, recovery key */
    GateSubmit,
    /// Typing in a gate field: clears its error; the recovery key is grouped as it is typed.
    GateTyped,
    GateGo { step: String },
    Forgot,
    GateBack,
    GateCancel,
    SetupQuicken,
    SetupAdd,
    SetupLook { look: String },
    KeyPrint,
    KeySave,
    /// What happened to the recovery key the page was asked to print or save.
    KeyKept { outcome: KeyOutcome },
    /* Preferences */
    PasswordForm { kind: String },
    NewKey,
    /// A file chosen in the page's file picker or dropped on the window, with its text.
    /// `more`: other files came with it (only one is taken at a time).
    FileChosen { name: String, text: String, #[serde(default)] more: bool },
    /// The Quicken 2017 file chosen in the shell's Open dialog, or None when it was cancelled.
    QuickenChosen { path: Option<String> },
}

#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
pub enum KeyOutcome {
    Printed,
    Downloaded,
    Saved { file: String, folder: String },
    Cancelled,
    Failed { error: String },
}

#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
pub enum ContextTarget {
    Txn(i64),
    Account(String),
    Bill(i64),
}

#[derive(Deserialize, Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum View {
    Account,
    All,
    Bills,
    Reconcile,
    Reports,
    Settings,
    Empty,
}

/// What the page must change. Only regions whose HTML differs from what the page already has are sent.
#[derive(Serialize, Debug, Default)]
pub struct Reply {
    /// (element id, inner HTML), parents before children.
    pub regions: Vec<(String, String)>,
    /// Set these controls' values (by name).
    pub values: BTreeMap<String, String>,
    /// A CSS selector to focus, and whether to select its text.
    pub focus: Option<(String, bool)>,
    /// Scroll this element into view.
    pub reveal: Option<String>,
    /// Scroll this element to its bottom.
    pub to_bottom: Option<String>,
    /// <dialog> id -> open.
    pub dialogs: BTreeMap<String, bool>,
    /// Mark this control aria-invalid.
    pub invalid: Option<String>,
    pub look: Option<String>,
    pub print: bool,
    /// The menu-bar items to grey out, sent when the set changes (every other item is on).
    pub menu_off: Option<Vec<String>>,
    /// A right-click menu to show: (item id, words); an empty id is a separator.
    pub menu: Option<Vec<(String, String)>>,
    /// Sent on Boot: key combination -> menu item id, for a browser page (the app's menu items carry the keys).
    pub keys: Option<BTreeMap<String, String>>,
    /// A gate screen covers the app.
    pub gated: bool,
    /// Ask where to save the recovery key (this text) and send `KeyKept`.
    pub save_key: Option<String>,
    /// Open the page's file picker; the chosen file comes back as `FileChosen`.
    pub pick_file: bool,
    /// Ask for a Quicken 2017 file with the system Open dialog; its path comes back as `QuickenChosen`.
    pub pick_quicken: bool,
    /// Send this once the print (or save) asked for here is done.
    pub after: Option<Intent>,
}

pub struct Msg {
    pub text: String,
    pub undo: bool,
}

pub struct Draft {
    pub date: String,
    pub num: String,
    pub payee: String,
    pub cat: String,
    pub split: Option<Vec<crate::model::Line>>,
    pub out: String,
    pub inn: String,
    pub clr: String,
    pub memo: String,
}

pub struct Edit {
    /// None for a new transaction.
    pub id: Option<i64>,
    pub draft: Draft,
    pub error: String,
    pub hint: Option<String>,
}

pub struct SplitLine {
    pub cat: String,
    pub memo: String,
    /// The amount as typed.
    pub raw: String,
    /// A saved transfer line's link to its leg, kept so the leg is updated, not made again.
    pub link: Option<String>,
    /// The saved line's fields this version doesn't name, put back when the window is closed with Done.
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// The split window: lines being edited for the transaction in `Ui::edit`.
pub struct SplitDlg {
    pub lines: Vec<SplitLine>,
    /// The transaction's amount, signed cents.
    pub total: i64,
    /// -1 when the transaction takes money out.
    pub sign: i64,
}

pub struct Ui {
    pub view: View,
    pub id: Option<String>,
    pub sel: Option<i64>,
    pub edit: Option<Edit>,
    pub filters: Filters,
    pub show_hidden: bool,
    /// The details panel is showing.
    pub details: bool,
    /// The register's sort column ("date", "num", "payee", "cat", "out", "in", "clr") and whether it runs backwards.
    pub sort: (String, bool),
    pub msg: Option<Msg>,
    pub split: Option<SplitDlg>,
    pub form: Option<crate::forms::Form>,
    pub gate: Option<crate::gate::Gate>,
    /// The values typed in the gate's fields, by name without "gate.".
    pub gate_vals: BTreeMap<String, String>,
    pub look: String,
    pub stamp: Option<crate::reconcile::Stamp>,
    /// The bill just marked as paid (an `Entered` id): its PAID stamp lands once.
    pub landing: Option<i64>,
    pub rep: crate::reports::Rep,
    /// All Transactions keeps its own selection, filters and sort ("acct" sorts by account).
    pub all_sel: Option<i64>,
    pub all_filters: Filters,
    pub all_sort: (String, bool),
    /// What to know about the Quicken file just brought in during setup.
    pub quicken_notes: Vec<String>,
}

impl Default for Ui {
    fn default() -> Self {
        Ui { view: View::Account, id: None, sel: None, edit: None, filters: Filters::default(), show_hidden: false, details: false,
            sort: ("date".into(), false),
            msg: None, split: None, form: None, gate: None, gate_vals: BTreeMap::new(), look: "drawer".into(), stamp: None, landing: None,
            rep: Default::default(), all_sel: None, all_filters: Filters::default(), all_sort: ("date".into(), false),
            quicken_notes: vec![] }
    }
}

struct Step {
    label: String,
    book: Book,
}

pub struct Session {
    pub book: Book,
    pub ui: Ui,
    pub today: String,
    pub sample: bool,
    /// Why saving is off (the saved book couldn't be read or is damaged).
    pub save_blocked: Option<String>,
    /// The saved book is locked: the session holds an empty book and saves nothing until it is opened.
    pub locked: Option<Lock>,
    undo: Vec<Step>,
    redo: Vec<Step>,
    store: Box<dyn Store>,
    last_saved: Option<String>,
    sent: BTreeMap<String, String>,
    menu_sent: Option<Vec<String>>,
    pub(crate) reply: Reply,
}

pub const SAMPLE_TODAY: &str = "2026-12-10";
const SAMPLE_BOOK: &str = include_str!("../fixtures/sample-book.json");
pub const EDITING: &str = "Save or cancel the transaction you are editing first.";

impl Session {
    pub fn new(store: Box<dyn Store>) -> Session {
        Session { book: Book::default(), ui: Ui::default(), today: SAMPLE_TODAY.into(), sample: false,
            save_blocked: None, locked: None, undo: vec![], redo: vec![], store, last_saved: None, sent: BTreeMap::new(), menu_sent: None,
            reply: Reply::default() }
    }

    pub fn dispatch(&mut self, req: Request) -> Reply {
        self.reply = Reply::default();
        if !self.sample && crate::format::is_iso(&req.today) {
            self.today = req.today.clone();
        }
        if let Some(l) = &req.look {
            self.ui.look = l.clone();
        }
        if let Intent::Boot { sample, hash } = &req.intent {
            self.boot(*sample, hash);
            self.menu_sent = None;
        } else {
            self.absorb(&req.fields);
            self.handle(&req);
        }
        crate::reconcile::check_view(self);
        self.pick_view();
        self.save();
        let mut reply = std::mem::take(&mut self.reply);
        for (id, html) in crate::views::render(self) {
            if self.sent.get(&id) != Some(&html) {
                // A region inside this one is replaced with it, so it must be sent again too.
                let prefix = format!("{id}/");
                self.sent.retain(|k, _| !k.starts_with(&prefix));
                self.sent.insert(id.clone(), html.clone());
                reply.regions.push((id.rsplit('/').next().unwrap().to_string(), html));
            }
        }
        let off = crate::menu::off(self);
        if self.menu_sent.as_ref() != Some(&off) {
            self.menu_sent = Some(off.clone());
            reply.menu_off = Some(off);
        }
        if let Some(st) = &mut self.ui.stamp {
            st.land = false;
        }
        self.ui.landing = None;
        let sheet_sent = reply.regions.iter().any(|(id, _)| id == "sheet");
        let none_picked = match self.ui.view {
            View::Account => self.ui.sel.is_none() && self.ui.edit.is_none(),
            View::All => self.ui.all_sel.is_none(),
            _ => false,
        };
        let by_date = ("date".to_string(), false);
        let newest_last = match self.ui.view {
            View::Account => self.ui.sort == by_date,
            View::All => self.ui.all_sort == by_date,
            _ => true,
        };
        if sheet_sent && none_picked && newest_last {
            reply.to_bottom = Some(".table-wrap".into());
        }
        let picked = match self.ui.view {
            View::All => self.ui.all_sel,
            View::Account => self.ui.sel,
            _ => None,
        };
        if let (true, Some(id), None) = (sheet_sent, picked, &reply.reveal) {
            reply.reveal = Some(format!(".register tr[data-id=\"{id}\"]"));
        }
        reply.dialogs.insert("split-dlg".into(), self.ui.split.is_some());
        reply.dialogs.insert("form-dlg".into(), self.ui.form.is_some());
        reply.gated = self.ui.gate.is_some();
        reply
    }

    fn boot(&mut self, sample: bool, hash: &str) {
        let look = std::mem::take(&mut self.ui.look);
        self.ui = Ui { look, ..Ui::default() };
        self.undo.clear();
        self.redo.clear();
        self.sent.clear();
        self.sample = sample;
        self.save_blocked = None;
        self.locked = None;
        if sample {
            self.book = Book::from_json(SAMPLE_BOOK).expect("the sample book is valid");
            self.book.setup = None;
            self.today = SAMPLE_TODAY.into();
        } else {
            self.book = Book::default();
            match self.store.open() {
                Err(e) => {
                    self.save_blocked = Some(format!(
                        "OpenQuickLedger couldn’t read your saved accounts ({e}). Nothing will be saved until it is fixed."))
                }
                Ok(Opened::Fresh) => {}
                Ok(Opened::Book(text)) => self.take_saved(text),
                Ok(Opened::Locked(l)) => {
                    self.locked = Some(l);
                    self.book.setup = None;
                }
            }
        }
        if hash == "#bills" {
            self.ui.view = View::Bills;
        }
        crate::gate::at_boot(self, hash);
        self.reply.keys = Some(crate::menu::keys());
    }

    /// The saved book, as the store gave it.
    fn take_saved(&mut self, text: String) {
        match Book::from_json(&text) {
            Ok(b) => {
                self.book = b;
                self.last_saved = Some(text);
            }
            Err(LoadError::Damaged) => {
                self.save_blocked = Some("Your saved accounts file is damaged, so OpenQuickLedger left it as it is and won’t save over it. Copies from the last few days are in its backups folder.".into())
            }
        }
    }

    /// Opens the locked book with `secret`. Ok when it opened (the book is loaded).
    pub(crate) fn unlock(&mut self, secret: Secret) -> Result<(), Refused> {
        let text = self.store.unlock(secret)?;
        self.locked = None;
        self.take_saved(text);
        Ok(())
    }

    pub(crate) fn store(&mut self) -> &mut dyn Store {
        self.store.as_mut()
    }

    /// Writes the book when it changed. Nothing is saved in sample mode, while locked, or when the saved book
    /// couldn't be read.
    fn save(&mut self) {
        if self.sample || self.save_blocked.is_some() || self.locked.is_some() {
            return;
        }
        let json = self.book.to_json();
        if self.last_saved.as_deref() == Some(json.as_str()) {
            return;
        }
        match self.store.save(&json) {
            Ok(()) => self.last_saved = Some(json),
            Err(e) => self.say_plain(&format!(
                "Couldn’t save your changes: {e}. They are still on screen; try again, or quit and reopen.")),
        }
    }

    /// The account views need an account: without one they show the first open one, or Empty when there are none.
    fn pick_view(&mut self) {
        if !matches!(self.ui.view, View::Account | View::Reconcile | View::Empty) {
            return;
        }
        if self.ui.id.as_deref().and_then(|id| self.book.acct(id)).is_none() {
            self.ui.id = self.book.accounts.iter().find(|a| !a.hidden && !a.closed).or(self.book.accounts.first())
                .map(|a| a.id.clone());
        }
        if self.ui.id.is_none() {
            self.ui.view = View::Empty;
        } else if self.ui.view == View::Empty {
            self.ui.view = View::Account;
        }
    }

    /// Takes the page's field values into the transaction being edited and the split window.
    fn absorb(&mut self, f: &BTreeMap<String, String>) {
        if let Some(e) = &mut self.ui.edit {
            let d = &mut e.draft;
            for (k, slot) in [("edit.date", &mut d.date), ("edit.num", &mut d.num), ("edit.payee", &mut d.payee),
                ("edit.cat", &mut d.cat), ("edit.out", &mut d.out), ("edit.in", &mut d.inn), ("edit.memo", &mut d.memo)] {
                if let Some(v) = f.get(k) {
                    *slot = v.clone();
                }
            }
        }
        if let Some(form) = &mut self.ui.form {
            form.absorb(f);
        }
        if self.ui.gate.is_some() {
            for (k, v) in f {
                if let Some(name) = k.strip_prefix("gate.") {
                    self.ui.gate_vals.insert(name.into(), v.clone());
                }
            }
        }
        if let Some(s) = &mut self.ui.split {
            for (n, l) in s.lines.iter_mut().enumerate() {
                for (k, slot) in [("cat", &mut l.cat), ("memo", &mut l.memo), ("amt", &mut l.raw)] {
                    if let Some(v) = f.get(&format!("split.{n}.{k}")) {
                        *slot = v.clone();
                    }
                }
            }
        }
    }

    fn handle(&mut self, req: &Request) {
        let i = req.intent.clone();
        // The look changes from anywhere; a gate screen or a form takes every other action itself.
        if let Intent::Menu { id } = &i {
            if let Some(look) = id.strip_prefix("look-") {
                self.reply.look = Some(look.into());
                return;
            }
        }
        if self.ui.gate.is_some() {
            crate::gate::handle(self, &i);
            return;
        }
        if self.ui.form.is_some() {
            crate::forms::handle(self, &i);
            return;
        }
        if crate::gate::handle_outside(self, &i) || crate::reconcile::handle(self, &i) || crate::bills::handle(self, &i) || crate::reports::handle(self, &i, req)
            || crate::all::handle(self, &i, req)
            || crate::register::handle(self, &i, req) {
            return;
        }
        if let Intent::FileChosen { .. } = &i {
            return crate::import::file_chosen(self, &i);
        }
        if let Intent::QuickenChosen { path } = &i {
            if let Some(path) = path {
                crate::quicken::chosen(self, path);
            }
            return;
        }
        if let Intent::Menu { id } = &i {
            crate::menu::command(self, id, req);
        }
        if let Intent::ContextMenu { on } = &i {
            crate::menu::context(self, on);
        }
    }

    /* ---------- shared by the screens ---------- */

    pub fn say(&mut self, text: &str, undo: bool) {
        self.ui.msg = Some(Msg { text: text.into(), undo });
    }

    pub fn say_plain(&mut self, text: &str) {
        self.say(text, false);
    }

    /// True (and says so) when a transaction is being edited, so the action must wait.
    pub fn blocked_by_edit(&mut self) -> bool {
        if self.ui.edit.is_some() {
            self.say_plain(EDITING);
            return true;
        }
        false
    }

    pub fn push_undo(&mut self, label: &str) {
        self.undo.push(Step { label: label.into(), book: self.book.clone() });
        if self.undo.len() > 50 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Drops the last undo point (an action that turned out to change nothing).
    pub fn drop_undo(&mut self) {
        self.undo.pop();
    }

    pub fn undo_label(&self) -> Option<&str> {
        self.undo.last().map(|s| s.label.as_str())
    }

    /// Undo moves the book back one step and keeps the step for redo; redo moves it forward again.
    pub fn can_step(&self, back: bool) -> bool {
        !(if back { &self.undo } else { &self.redo }).is_empty()
    }

    pub fn step(&mut self, back: bool) {
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        let Some(s) = from.pop() else {
            return self.say_plain(if back { "Nothing to undo." } else { "Nothing to redo." });
        };
        // Security, setup progress and import numbering are not undone.
        let keep = (self.book.security.clone(), self.book.setup.clone(), self.book.dl_seq);
        to.push(Step { label: s.label.clone(), book: std::mem::replace(&mut self.book, s.book) });
        (self.book.security, self.book.setup, self.book.dl_seq) = keep;
        self.ui.edit = None;
        self.ui.split = None;
        if let (Some(id), Some(sel)) = (&self.ui.id, self.ui.sel) {
            if self.book.acct(id).and_then(|a| a.txn(sel)).is_none() {
                self.ui.sel = None;
            }
        }
        self.say_plain(&format!("{} {}.", if back { "Undid" } else { "Redid" }, s.label));
        self.focus_row();
    }

    pub fn cur(&self) -> Option<&crate::model::Account> {
        self.ui.id.as_deref().and_then(|id| self.book.acct(id))
    }

    pub fn cur_index(&self) -> Option<usize> {
        let id = self.ui.id.as_deref()?;
        self.book.accounts.iter().position(|a| a.id == id)
    }

    pub fn focus(&mut self, selector: &str, select: bool) {
        self.reply.focus = Some((selector.into(), select));
    }

    pub fn focus_row(&mut self) {
        if let Some(sel) = self.ui.sel {
            self.focus(&format!(".register tr[data-id=\"{sel}\"]"), false);
        }
    }

    pub fn focus_field(&mut self, name: &str) {
        self.focus(&format!("[name=\"{name}\"]"), true);
    }

    pub fn reply(&mut self) -> &mut Reply {
        &mut self.reply
    }

    /// Replaces the book, for the dev server's POST /book (walkthroughs set up a case with it).
    pub fn replace_book(&mut self, json: &str) -> Result<(), String> {
        self.book = Book::from_json(json).map_err(|_| "not a book".to_string())?;
        Ok(())
    }

    /// The book as the page would save it, for tests and the dev server's GET /book.
    pub fn book_json(&self) -> String {
        self.book.to_json()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub struct Mem(pub Option<String>);
    impl Store for Mem {
        fn open(&mut self) -> Result<Opened, String> {
            Ok(self.0.clone().map_or(Opened::Fresh, Opened::Book))
        }
        fn save(&mut self, json: &str) -> Result<(), String> {
            self.0 = Some(json.into());
            Ok(())
        }
    }

    pub fn go(s: &mut Session, intent: Intent) -> Reply {
        s.dispatch(Request { intent, today: SAMPLE_TODAY.into(), ..Default::default() })
    }

    pub fn with(s: &mut Session, intent: Intent, fields: &[(&str, &str)]) -> Reply {
        let fields = fields.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        s.dispatch(Request { intent, fields, today: SAMPLE_TODAY.into(), ..Default::default() })
    }

    pub fn sample() -> Session {
        let mut s = Session::new(Box::new(Mem(None)));
        go(&mut s, Intent::Boot { sample: true, hash: String::new() });
        s
    }

    #[test]
    fn boot_sends_every_region_then_only_changes() {
        let mut s = sample();
        let r = go(&mut s, Intent::Refresh);
        assert!(r.regions.is_empty(), "{:?}", r.regions.iter().map(|x| &x.0).collect::<Vec<_>>());
        let r = go(&mut s, Intent::OpenAccount { id: "visa".into() });
        assert!(r.regions.iter().any(|(id, _)| id == "sheet"));
    }

    /// A store that locks like crates/store: the password, the recovery key, and whether this Mac has the key.
    #[derive(Default)]
    pub struct VaultState {
        pub book: Option<String>,
        pub pw: Option<String>,
        pub rec: Option<String>,
        pub on_this_mac: bool,
        /// Every change to the keys fails with this, as a full disk or a denied Keychain would.
        pub fail: Option<String>,
        /// Opening fails with this.
        pub broken: Option<String>,
        /// Saving fails with this.
        pub full: Option<String>,
    }

    pub struct Vault(pub std::sync::Arc<std::sync::Mutex<VaultState>>);

    impl Store for Vault {
        fn open(&mut self) -> Result<Opened, String> {
            let v = self.0.lock().unwrap();
            if let Some(e) = &v.broken {
                return Err(e.clone());
            }
            Ok(match (&v.book, v.on_this_mac, &v.pw, &v.rec) {
                (None, ..) => Opened::Fresh,
                (Some(b), true, ..) => Opened::Book(b.clone()),
                (_, false, Some(_), _) => Opened::Locked(Lock::Password),
                (_, false, None, Some(_)) => Opened::Locked(Lock::NoKey),
                _ => return Err("no key".into()),
            })
        }
        fn save(&mut self, json: &str) -> Result<(), String> {
            if let Some(e) = self.0.lock().unwrap().full.clone() {
                return Err(e);
            }
            self.0.lock().unwrap().book = Some(json.into());
            Ok(())
        }
        fn unlock(&mut self, secret: Secret) -> Result<String, Refused> {
            let v = self.0.lock().unwrap();
            if let Some(e) = &v.broken {
                return Err(Refused::Failed(e.clone()));
            }
            let ok = match secret {
                Secret::Password(p) => v.pw.as_deref() == Some(p),
                Secret::Recovery(k) if v.rec.is_none() => return Err(Refused::NoRecoveryKey).map(|()| k.into()),
                Secret::Recovery(k) => v.rec.as_deref() == Some(k),
            };
            if ok { Ok(v.book.clone().unwrap()) } else { Err(Refused::Wrong) }
        }
        fn set_recovery(&mut self, key: &str) -> Result<(), String> {
            if let Some(e) = self.0.lock().unwrap().fail.clone() {
                return Err(e);
            }
            self.0.lock().unwrap().rec = Some(key.into());
            Ok(())
        }
        fn set_password(&mut self, pw: Option<&str>) -> Result<(), String> {
            if let Some(e) = self.0.lock().unwrap().fail.clone() {
                return Err(e);
            }
            let mut v = self.0.lock().unwrap();
            v.pw = pw.map(Into::into);
            v.on_this_mac = pw.is_none();
            Ok(())
        }
        fn remember(&mut self) -> Result<(), String> {
            if let Some(e) = self.0.lock().unwrap().fail.clone() {
                return Err(e);
            }
            self.0.lock().unwrap().on_this_mac = true;
            Ok(())
        }
    }

    /// A finished book with a recovery key, `pw` as its password (or none), kept in a Vault.
    fn vault(pw: Option<&str>) -> (std::sync::Arc<std::sync::Mutex<VaultState>>, Session) {
        let mut b = Book::from_json(SAMPLE_BOOK).unwrap();
        b.setup = None;
        b.security.key_hash = Some(crate::security::sha256(&crate::security::norm_key(crate::security::SAMPLE_KEY)));
        b.security.pw_hash = pw.map(crate::security::sha256);
        let st = std::sync::Arc::new(std::sync::Mutex::new(VaultState { book: Some(b.to_json()), pw: pw.map(Into::into),
            rec: Some(crate::security::norm_key(crate::security::SAMPLE_KEY)), on_this_mac: pw.is_none(), fail: None, broken: None, full: None }));
        let mut s = Session::new(Box::new(Vault(st.clone())));
        go(&mut s, Intent::Boot { sample: false, hash: String::new() });
        (st, s)
    }

    fn gate_title(s: &mut Session) -> String {
        let html = crate::gate::render(s);
        html.split("<h1 id=\"gate-title\">").nth(1).and_then(|x| x.split('<').next()).unwrap_or("").to_string()
    }

    #[test]
    fn setup_finishes_only_once_the_recovery_key_is_kept_and_the_store_holds_it() {
        let (st, mut s) = vault(None);
        st.lock().unwrap().rec = None;
        s.book.setup = Some("done".into());
        s.book.security.key_hash = None;
        crate::gate::at_boot(&mut s, "");
        go(&mut s, Intent::GateGo { step: "finish".into() });
        assert_eq!(gate_title(&mut s), "Save your recovery key");
        go(&mut s, Intent::GateSubmit);
        assert!(s.book.setup.is_some() && st.lock().unwrap().rec.is_none(), "Continue waits until it is printed or saved");
        go(&mut s, Intent::KeyKept { outcome: crate::controller::KeyOutcome::Printed });
        go(&mut s, Intent::GateSubmit);
        let Some(rec) = st.lock().unwrap().rec.clone() else { panic!("the store has no recovery key") };
        assert!(s.ui.gate.is_none() && s.book.setup.is_none());
        assert_eq!(s.book.security.key_hash, Some(crate::security::sha256(&rec)));
    }

    #[test]
    fn a_locked_book_opens_only_with_its_password_and_saves_nothing_until_then() {
        let (st, mut s) = vault(Some("maple street"));
        assert_eq!(s.locked, Some(Lock::Password));
        assert!(s.book.accounts.is_empty(), "nothing of the book is in memory while locked");
        let before = st.lock().unwrap().book.clone();
        with(&mut s, Intent::GateSubmit, &[("gate.pw", "oak street")]);
        assert!(crate::gate::render(&s).contains("That isn’t the password"));
        assert_eq!(st.lock().unwrap().book, before, "nothing saved over the locked book");
        with(&mut s, Intent::GateSubmit, &[("gate.pw", "maple street")]);
        assert!(s.ui.gate.is_none() && s.locked.is_none() && !s.book.accounts.is_empty());
    }

    #[test]
    fn forgot_password_the_recovery_key_opens_it_and_a_new_password_locks_it() {
        let (st, mut s) = vault(Some("maple street"));
        go(&mut s, Intent::Forgot);
        with(&mut s, Intent::GateSubmit, &[("gate.key", "K7QM-4TRX-9W2H-PZ3N-6YDF-8BCB")]);
        assert!(crate::gate::render(&s).contains("That isn’t the recovery key"));
        with(&mut s, Intent::GateSubmit, &[("gate.key", "k7qm 4trx 9w2h pz3n 6ydf 8bca")]);
        assert_eq!(gate_title(&mut s), "Choose a new password");
        with(&mut s, Intent::GateSubmit, &[("gate.pw1", "elm road north"), ("gate.pw2", "elm road north")]);
        assert!(s.ui.gate.is_none());
        let v = st.lock().unwrap();
        assert_eq!((v.pw.as_deref(), v.on_this_mac), (Some("elm road north"), false));
    }

    #[test]
    fn on_a_new_mac_the_recovery_key_opens_it_and_keeps_the_key_there() {
        let (st, mut s) = vault(None);
        assert!(s.ui.gate.is_none(), "the key is on this Mac: no gate");
        st.lock().unwrap().on_this_mac = false;
        go(&mut s, Intent::Boot { sample: false, hash: String::new() });
        assert_eq!(s.locked, Some(Lock::NoKey));
        with(&mut s, Intent::GateSubmit, &[("gate.key", "K7QM4TRX9W2HPZ3N6YDF8BCA")]);
        assert!(s.ui.gate.is_none() && !s.book.accounts.is_empty());
        assert!(st.lock().unwrap().on_this_mac);
        go(&mut s, Intent::Boot { sample: false, hash: String::new() });
        assert!(s.ui.gate.is_none(), "next time it opens without asking");
    }

    #[test]
    fn preferences_turn_the_password_on_and_off_in_the_store() {
        let (st, mut s) = vault(None);
        go(&mut s, Intent::PasswordForm { kind: "on".into() });
        with(&mut s, Intent::FormSubmit, &[("form.pw1", "maple street"), ("form.pw2", "maple street")]);
        let pw = |st: &std::sync::Arc<std::sync::Mutex<VaultState>>| { let v = st.lock().unwrap(); (v.pw.clone(), v.on_this_mac) };
        assert_eq!(pw(&st), (Some("maple street".into()), false));
        go(&mut s, Intent::Boot { sample: false, hash: String::new() });
        assert_eq!(s.locked, Some(Lock::Password));
        with(&mut s, Intent::GateSubmit, &[("gate.pw", "maple street")]);
        go(&mut s, Intent::PasswordForm { kind: "change".into() });
        with(&mut s, Intent::FormSubmit, &[("form.cur", "maple street"), ("form.pw1", "oak lane 22"), ("form.pw2", "oak lane 22")]);
        assert_eq!(pw(&st), (Some("oak lane 22".into()), false));
        go(&mut s, Intent::Boot { sample: false, hash: String::new() });
        with(&mut s, Intent::GateSubmit, &[("gate.pw", "maple street")]);
        assert_eq!(s.locked, Some(Lock::Password), "the old password no longer opens it");
        with(&mut s, Intent::GateSubmit, &[("gate.pw", "oak lane 22")]);
        assert_eq!(s.locked, None);
        go(&mut s, Intent::PasswordForm { kind: "off".into() });
        with(&mut s, Intent::FormSubmit, &[("form.cur", "oak lane 22")]);
        assert_eq!(pw(&st), (None, true));
    }

    #[test]
    fn sample_mode_never_changes_the_stores_keys() {
        let st = std::sync::Arc::new(std::sync::Mutex::new(VaultState::default()));
        let mut s = Session::new(Box::new(Vault(st.clone())));
        go(&mut s, Intent::Boot { sample: true, hash: String::new() });
        go(&mut s, Intent::PasswordForm { kind: "on".into() });
        with(&mut s, Intent::FormSubmit, &[("form.pw1", "maple street"), ("form.pw2", "maple street")]);
        assert!(s.book.security.pw_hash.is_some());
        let v = st.lock().unwrap();
        assert!(v.pw.is_none() && v.book.is_none());
    }

    #[test]
    fn a_damaged_book_blocks_saving() {
        let mut s = Session::new(Box::new(Mem(Some(r#"{"seq":1,"accounts":5}"#.into()))));
        go(&mut s, Intent::Boot { sample: false, hash: String::new() });
        assert!(s.save_blocked.as_deref().unwrap().contains("damaged"));
    }

    fn fail(st: &std::sync::Arc<std::sync::Mutex<VaultState>>) {
        st.lock().unwrap().fail = Some("the disk is full".into());
    }

    #[test]
    fn when_the_store_cant_open_the_book_it_says_so_and_keeps_asking() {
        let (st, mut s) = vault(Some("maple street"));
        st.lock().unwrap().broken = Some("the disk is full".into());
        with(&mut s, Intent::GateSubmit, &[("gate.pw", "maple street")]);
        assert!(crate::gate::render(&s).contains("Couldn’t open your accounts (the disk is full). Quit OpenQuickLedger and open it again."));
        assert_eq!(s.locked, Some(Lock::Password));
    }

    #[test]
    fn a_book_without_a_recovery_key_says_only_the_password_opens_it() {
        let (st, mut s) = vault(Some("maple street"));
        st.lock().unwrap().rec = None;
        go(&mut s, Intent::Forgot);
        with(&mut s, Intent::GateSubmit, &[("gate.key", "K7QM-4TRX-9W2H-PZ3N-6YDF-8BCA")]);
        assert!(crate::gate::render(&s).contains("No recovery key was made for these accounts"));
        assert_eq!(s.locked, Some(Lock::Password));

        let (_, mut s) = vault(None);
        s.book.security.key_hash = None;
        s.book.security.pw_hash = Some(crate::security::sha256("maple street"));
        crate::gate::at_boot(&mut s, "");
        go(&mut s, Intent::Forgot);
        with(&mut s, Intent::GateSubmit, &[("gate.key", "K7QM-4TRX-9W2H-PZ3N-6YDF-8BCA")]);
        assert!(crate::gate::render(&s).contains("No recovery key was made for these accounts"));
    }

    #[test]
    fn a_new_password_the_store_cant_keep_is_not_set() {
        let (st, mut s) = vault(Some("maple street"));
        go(&mut s, Intent::Forgot);
        with(&mut s, Intent::GateSubmit, &[("gate.key", "K7QM-4TRX-9W2H-PZ3N-6YDF-8BCA")]);
        fail(&st);
        with(&mut s, Intent::GateSubmit, &[("gate.pw1", "elm road north"), ("gate.pw2", "elm road north")]);
        assert!(crate::gate::render(&s).contains("Couldn’t set the new password (the disk is full)."));
        assert_eq!(st.lock().unwrap().pw.as_deref(), Some("maple street"));
        assert_eq!(gate_title(&mut s), "Choose a new password");
    }

    #[test]
    fn on_a_new_mac_a_key_that_cant_be_kept_still_opens_the_book_and_says_so() {
        let (st, mut s) = vault(None);
        st.lock().unwrap().on_this_mac = false;
        go(&mut s, Intent::Boot { sample: false, hash: String::new() });
        fail(&st);
        with(&mut s, Intent::GateSubmit, &[("gate.key", "K7QM4TRX9W2HPZ3N6YDF8BCA")]);
        assert!(s.ui.gate.is_none() && !s.book.accounts.is_empty());
        assert!(s.ui.msg.as_ref().unwrap().text.contains("the key couldn’t be saved on this Mac (the disk is full)"));
        assert!(!st.lock().unwrap().on_this_mac);
    }

    #[test]
    fn a_new_recovery_key_the_store_cant_keep_is_not_used() {
        let (st, mut s) = vault(None);
        s.book.security.key_hash = None;
        s.book.security.key_saved = None;
        let html = crate::gate::settings(&s);
        assert!(html.contains("<b>Not made yet.</b>") && html.contains("Make a recovery key first, below."), "{html}");
        go(&mut s, Intent::NewKey);
        go(&mut s, Intent::KeyKept { outcome: KeyOutcome::Failed { error: "no room".into() } });
        assert!(crate::gate::render(&s).contains("Couldn’t save the file (no room). Print the key instead, or try again."));
        go(&mut s, Intent::KeyKept { outcome: KeyOutcome::Printed });
        fail(&st);
        go(&mut s, Intent::GateSubmit);
        assert!(crate::gate::render(&s).contains("Couldn’t keep the new key (the disk is full). Choose Continue to try again."));
        assert!(s.book.security.key_hash.is_none());
        st.lock().unwrap().fail = None;
        go(&mut s, Intent::GateSubmit);
        assert_eq!(s.ui.msg.as_ref().unwrap().text, "Your recovery key is made. A password can be turned on now, if you want one.");
        assert!(crate::gate::settings(&s).contains("Make a new recovery key…"));
    }

    #[test]
    fn saved_accounts_that_cant_be_read_are_never_saved_over() {
        let (st, mut s) = vault(None);
        let before = st.lock().unwrap().book.clone();
        st.lock().unwrap().broken = Some("permission denied".into());
        go(&mut s, Intent::Boot { sample: false, hash: String::new() });
        assert_eq!(s.save_blocked.as_deref(),
            Some("OpenQuickLedger couldn’t read your saved accounts (permission denied). Nothing will be saved until it is fixed."));
        go(&mut s, Intent::Menu { id: "reconcile".into() });
        st.lock().unwrap().broken = None;
        go(&mut s, Intent::PasswordForm { kind: "on".into() });
        assert_eq!(st.lock().unwrap().book, before);
    }

    #[test]
    fn a_save_that_fails_says_so_and_keeps_the_change_on_screen() {
        let (st, mut s) = vault(None);
        st.lock().unwrap().full = Some("the disk is full".into());
        go(&mut s, Intent::OpenAccount { id: "chk".into() });
        go(&mut s, Intent::Edit { id: None });
        with(&mut s, Intent::SaveEdit, &[("edit.payee", "Bakery"), ("edit.out", "4.50")]);
        assert_eq!(s.ui.msg.as_ref().unwrap().text,
            "Couldn’t save your changes: the disk is full. They are still on screen; try again, or quit and reopen.");
        assert!(s.cur().unwrap().txns.iter().any(|t| t.payee == "Bakery"));
        st.lock().unwrap().full = None;
        go(&mut s, Intent::Refresh);
        assert!(st.lock().unwrap().book.as_deref().unwrap().contains("Bakery"), "saved once the disk has room");
    }

    #[test]
    fn undo_keeps_the_last_fifty_steps() {
        let mut s = sample();
        for i in 0..55 {
            s.push_undo(&format!("step {i}"));
        }
        assert_eq!(s.undo.len(), 50);
        assert_eq!(s.undo[0].label, "step 5");
        assert_eq!(s.undo_label(), Some("step 54"));
    }

    #[test]
    fn a_password_the_store_cant_change_stays_as_it_was() {
        let (st, mut s) = vault(None);
        go(&mut s, Intent::PasswordForm { kind: "on".into() });
        fail(&st);
        let r = with(&mut s, Intent::FormSubmit, &[("form.pw1", "maple street"), ("form.pw2", "maple street")]);
        assert_eq!(s.ui.form.as_ref().unwrap().err, "Couldn’t change the password (the disk is full). Choose Save to try again.");
        assert_eq!(r.invalid.as_deref(), Some("form.pw1"));
        assert!(s.book.security.pw_hash.is_none() && st.lock().unwrap().pw.is_none());
    }

    #[test]
    fn a_bills_link_opens_on_bills() {
        let mut s = Session::new(Box::new(Mem(None)));
        go(&mut s, Intent::Boot { sample: true, hash: "#bills".into() });
        assert_eq!(s.ui.view, View::Bills);
    }
}
