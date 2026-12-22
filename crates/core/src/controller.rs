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
    fn unlock(&mut self, secret: Secret) -> Result<String, Refused>;
    /// Lets this (normalized) recovery key open the book from now on.
    fn set_recovery(&mut self, key: &str) -> Result<(), String>;
    /// Some: the book opens only with this password (or the recovery key). None: it opens without asking.
    fn set_password(&mut self, pw: Option<&str>) -> Result<(), String>;
    /// After the recovery key opened it on a Mac without the key: keep the key on this Mac again.
    fn remember(&mut self) -> Result<(), String>;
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
    Boot {
        sample: bool,
        hash: String,
    },
    /// Nothing changed; re-render (after a focus or a native dialog).
    #[default]
    Refresh,
    /// A menu-bar or right-click item, by id (`menu::BAR`, or a right-click menu).
    Menu {
        id: String,
    },
    /// Right-click on something that has a menu.
    ContextMenu {
        on: ContextTarget,
    },
    Open {
        view: View,
    },
    OpenAccount {
        id: String,
    },
    ToggleHidden,
    /// Shows or hides the details panel beside the register (Quicken's Inspector, Shift-Cmd-I).
    ToggleDetails,
    /// A column header was clicked: sort by it, or flip the order when it already sorts.
    Sort {
        col: Col,
    },
    Select {
        id: i64,
    },
    Move {
        step: i64,
    },
    /// Start editing a transaction, or a new one when `id` is None.
    Edit {
        id: Option<i64>,
    },
    SaveEdit,
    CancelEdit,
    /// The payee was chosen in a new transaction: fill in the rest from the last one.
    PayeeChosen,
    /// A Quicken date key pressed in a date field.
    DateKey {
        key: String,
        field: String,
    },
    ToggleCleared {
        id: i64,
    },
    Unreconcile {
        id: i64,
    },
    Delete,
    Duplicate,
    Undo,
    Redo,
    Filter {
        key: String,
    },
    ResetFilters,
    ClearSearch,
    Reopen,
    OpenSplit {
        id: Option<i64>,
    },
    SplitChanged,
    SplitAddLine,
    SplitRemoveLine {
        n: usize,
    },
    SplitAdjust,
    SplitDone,
    SplitCancel,
    /// Mark one transaction from the bank as reviewed, or all of them in this account.
    Review {
        id: Option<i64>,
    },
    ShowUnreviewed,
    /* Bills */
    BillEnter {
        id: i64,
    },
    BillSkip {
        id: i64,
    },
    BillEdit {
        id: i64,
    },
    BillNew,
    /// Show in register, for a bill already paid (an `Entered` id).
    BillGoto {
        id: i64,
    },
    BillDelete,
    /// All Transactions: open this transaction's register at it.
    GoTo {
        id: i64,
    },
    /* Reports */
    RepOpen {
        id: String,
    },
    RepList,
    RepBack,
    /// A summary line: its transactions. `kind` is parent, cat or payee.
    RepDrill {
        kind: String,
        value: String,
    },
    RepPrint,
    /// A report setting changed: `rep.<key>` holds its value.
    RepSet {
        key: String,
    },
    /* Reconcile */
    RecTick {
        id: i64,
    },
    /// Arrow keys in the Clr list: focus this row's tick.
    RecFocus {
        id: i64,
    },
    RecFinish,
    RecLater,
    RecAdd,
    RecEdit {
        id: i64,
    },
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
    GateGo {
        step: String,
    },
    Forgot,
    GateBack,
    GateCancel,
    SetupQuicken,
    SetupAdd,
    SetupLook {
        look: String,
    },
    KeyPrint,
    KeySave,
    /// What happened to the recovery key the page was asked to print or save.
    KeyKept {
        outcome: KeyOutcome,
    },
    /* Preferences */
    PasswordForm {
        kind: crate::forms::PwChange,
    },
    NewKey,
    /// A file chosen in the page's file picker or dropped on the window, with its text.
    /// `more`: other files came with it (only one is taken at a time).
    FileChosen {
        name: String,
        text: String,
        #[serde(default)]
        more: bool,
    },
    /// The Quicken 2017 file chosen in the shell's Open dialog, or None when it was cancelled.
    QuickenChosen {
        path: Option<String>,
    },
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
    pub clr: crate::model::Clr,
    pub memo: String,
}

pub struct Edit {
    /// None for a new transaction.
    pub id: Option<i64>,
    /// The id of the account it is in or goes to.
    pub acct: String,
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

/// A column a transaction list sorts by. Only All Transactions has Account; only the register has Check #.
#[derive(Deserialize, Serialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Col {
    #[default]
    Date,
    Num,
    Acct,
    Payee,
    Cat,
    Out,
    In,
    Clr,
}

impl Col {
    pub fn name(self) -> &'static str {
        match self {
            Col::Date => "date",
            Col::Num => "num",
            Col::Acct => "acct",
            Col::Payee => "payee",
            Col::Cat => "cat",
            Col::Out => "out",
            Col::In => "in",
            Col::Clr => "clr",
        }
    }
}

/// Date order, oldest first, unless a column header was clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Sort {
    pub col: Col,
    pub back: bool,
}

impl Sort {
    /// A header click: sort by its column, or flip the order when it already sorts.
    pub fn click(&mut self, col: Col) {
        *self = Sort { col, back: self.col == col && !self.back };
    }
}

/// What a transaction list keeps: the picked row, the filters and the sort. See `list`.
#[derive(Debug, Default)]
pub struct ListState {
    pub sel: Option<i64>,
    pub filters: Filters,
    pub sort: Sort,
}

pub struct Ui {
    pub view: View,
    pub id: Option<String>,
    /// The register's selection, filters and sort.
    pub reg: ListState,
    pub edit: Option<Edit>,
    pub show_hidden: bool,
    /// The details panel is showing.
    pub details: bool,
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
    /// All Transactions keeps its own selection, filters and sort.
    pub all: ListState,
    /// What to know about the Quicken file just brought in during setup.
    pub quicken_notes: Vec<String>,
}

impl Default for Ui {
    fn default() -> Self {
        Ui {
            view: View::Account,
            id: None,
            reg: ListState::default(),
            edit: None,
            show_hidden: false,
            details: false,
            msg: None,
            split: None,
            form: None,
            gate: None,
            gate_vals: BTreeMap::new(),
            look: "drawer".into(),
            stamp: None,
            landing: None,
            rep: Default::default(),
            all: ListState::default(),
            quicken_notes: vec![],
        }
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
        Session {
            book: Book::default(),
            ui: Ui::default(),
            today: SAMPLE_TODAY.into(),
            sample: false,
            save_blocked: None,
            locked: None,
            undo: vec![],
            redo: vec![],
            store,
            last_saved: None,
            sent: BTreeMap::new(),
            menu_sent: None,
            reply: Reply::default(),
        }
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
        let listing = matches!(self.ui.view, View::Account | View::All);
        let none_picked = listing && self.list().sel.is_none() && self.ui.edit.is_none();
        let newest_last = !listing || self.list().sort == Sort::default();
        if sheet_sent && none_picked && newest_last {
            reply.to_bottom = Some(".table-wrap".into());
        }
        let picked = self.list().sel.filter(|_| listing);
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
                    "OpenQuickLedger couldn’t read your saved accounts ({e}). Nothing will be saved until it is fixed."
                ))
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
            self.show(View::Bills);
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
                "Couldn’t save your changes: {e}. They are still on screen; try again, or quit and reopen."
            )),
        }
    }

    /// The account views need an account: without one they show the first open one, or Empty when there are none.
    fn pick_view(&mut self) {
        if !matches!(self.ui.view, View::Account | View::Reconcile | View::Empty) {
            return;
        }
        if self.ui.id.as_deref().and_then(|id| self.book.acct(id)).is_none() {
            self.ui.id = self
                .book
                .accounts
                .iter()
                .find(|a| !a.hidden && !a.closed)
                .or(self.book.accounts.first())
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
            for (k, slot) in [
                ("edit.date", &mut d.date),
                ("edit.num", &mut d.num),
                ("edit.payee", &mut d.payee),
                ("edit.cat", &mut d.cat),
                ("edit.out", &mut d.out),
                ("edit.in", &mut d.inn),
                ("edit.memo", &mut d.memo),
            ] {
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
        use crate::{all, bills, gate, list, menu, reconcile, register, reports};
        use Intent::*;
        // Every intent names who takes it. Where two may, the first that claims it wins.
        match &i {
            Menu { id } => menu::command(self, id, req),
            ContextMenu { on } => menu::context(self, on),
            PasswordForm { .. } | NewKey => _ = gate::handle_outside(self, &i),
            FileChosen { .. } => crate::import::file_chosen(self, &i),
            QuickenChosen { path } => {
                if let Some(path) = path {
                    crate::quicken::chosen(self, path);
                }
            }
            RecTick { .. } | RecFocus { .. } | RecFinish | RecLater | RecAdd | RecEdit { .. } | RecStatement => {
                _ = reconcile::handle(self, &i)
            }
            BillEnter { .. } | BillSkip { .. } | BillEdit { .. } | BillNew | BillGoto { .. } => {
                _ = bills::handle(self, &i)
            }
            RepOpen { .. } | RepList | RepBack | RepDrill { .. } | RepPrint | RepSet { .. } => {
                _ = reports::handle(self, &i, req)
            }
            DateKey { .. } => _ = reports::handle(self, &i, req) || register::handle(self, &i, req),
            Edit { .. } => _ = all::handle(self, &i) || register::handle(self, &i, req),
            Move { .. } => _ = all::handle(self, &i) || list::handle(self, &i, req),
            Select { .. } | Sort { .. } | Filter { .. } | ResetFilters | ClearSearch => _ = list::handle(self, &i, req),
            Open { .. }
            | OpenAccount { .. }
            | ToggleHidden
            | ToggleDetails
            | SaveEdit
            | CancelEdit
            | PayeeChosen
            | ToggleCleared { .. }
            | Unreconcile { .. }
            | Delete
            | Duplicate
            | Undo
            | Redo
            | Reopen
            | OpenSplit { .. }
            | SplitChanged
            | SplitAddLine
            | SplitRemoveLine { .. }
            | SplitAdjust
            | SplitDone
            | SplitCancel
            | Review { .. }
            | ShowUnreviewed
            | GoTo { .. } => _ = register::handle(self, &i, req),
            // Boot is taken before this. The rest belong to a gate screen or a form that is gone: a page that hadn't
            // caught up sent them.
            Boot { .. }
            | Refresh
            | FormSubmit
            | FormCancel
            | FormChanged
            | RecAdjust
            | BillDelete
            | GateSubmit
            | GateTyped
            | GateGo { .. }
            | Forgot
            | GateBack
            | GateCancel
            | SetupQuicken
            | SetupAdd
            | SetupLook { .. }
            | KeyPrint
            | KeySave
            | KeyKept { .. } => {}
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
        let before = crate::list::ids(self);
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
        if self.ui.view == View::All {
            crate::list::reselect(self, &before);
        } else if crate::list::picked(self).is_none() {
            self.list_mut().sel = None;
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
        if let Some(sel) = self.list().sel {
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
pub(crate) mod tests;
