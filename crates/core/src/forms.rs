//! The dialog form (#form-dlg): New account, and the password forms from Preferences. Its fields are named
//! "form.<name>"; the values typed are kept in `Form::vals`.

use std::collections::BTreeMap;

use serde_json::Map;

use crate::controller::{Intent, Session, View};
use crate::format::{date_key, esc, mdy, parse_amount, parse_date};
use crate::model::{Account, Filters};
use crate::security;

pub struct Form {
    pub kind: FormKind,
    pub vals: BTreeMap<String, String>,
    pub err: String,
}

pub enum FormKind {
    /// `for_setup`: opened from the setup screen, which lists the account and stays open.
    NewAccount { for_setup: bool },
    /// "on", "change" or "off".
    Password(String),
    Import(crate::import::ImportForm),
    Rec(crate::reconcile::RecForm),
    Bill(crate::bills::BillForm),
}

impl Form {
    pub fn new(kind: FormKind) -> Form {
        let mut vals = BTreeMap::new();
        if matches!(kind, FormKind::NewAccount { .. }) {
            vals.insert("type".into(), "checking".into());
        }
        Form { kind, vals, err: String::new() }
    }

    pub fn absorb(&mut self, f: &BTreeMap<String, String>) {
        for (k, v) in f {
            if let Some(name) = k.strip_prefix("form.") {
                self.vals.insert(name.into(), v.clone());
            }
        }
    }

    pub fn val(&self, name: &str) -> &str {
        self.vals.get(name).map(String::as_str).unwrap_or("")
    }
}

/// value, words, kind, register sub-type, sidebar group.
pub const ACCOUNT_TYPES: [(&str, &str, &str, Option<&str>, &str); 6] = [
    ("checking", "Checking", "bank", None, "banking"),
    ("savings", "Savings", "bank", Some("savings"), "banking"),
    ("card", "Credit card", "card", None, "cards"),
    ("cash", "Cash", "bank", Some("cash"), "banking"),
    ("asset", "Something you own (a house, a car)", "asset", None, "property"),
    ("debt", "A loan or mortgage", "debt", None, "property"),
];

pub fn type_of(v: &str) -> (&'static str, &'static str, &'static str, Option<&'static str>, &'static str) {
    ACCOUNT_TYPES.iter().copied().find(|t| t.0 == v).unwrap_or(ACCOUNT_TYPES[0])
}

pub fn is_owed(v: &str) -> bool {
    matches!(type_of(v).2, "card" | "debt")
}

pub fn open(s: &mut Session, kind: FormKind) {
    s.ui.form = Some(Form::new(kind));
    s.focus("#form-dlg input:not([type=radio]):not([readonly]), #form-dlg select", true);
}

pub fn fail(s: &mut Session, msg: &str, field: &str) {
    if let Some(f) = &mut s.ui.form {
        f.err = msg.into();
    }
    let name = format!("form.{field}");
    s.focus(&format!("#form-dlg [name=\"{name}\"]"), true);
    s.reply().invalid = Some(name);
}

pub fn handle(s: &mut Session, i: &Intent) {
    if crate::import::handle(s, i) || crate::reconcile::handle_form(s, i) || crate::bills::handle_form(s, i) {
        return;
    }
    match i {
        Intent::FormCancel => {
            s.ui.form = None;
            s.focus_row();
        }
        Intent::FormChanged => {
            if let Some(f) = &mut s.ui.form {
                f.err.clear();
            }
        }
        Intent::FormSubmit => submit(s),
        Intent::DateKey { key, field } => {
            let Some(name) = field.strip_prefix("form.") else { return };
            let today = s.today.clone();
            let Some(f) = &mut s.ui.form else { return };
            let cur = parse_date(f.val(name), &today).unwrap_or_else(|| today.clone());
            if let Some(d) = date_key(key, &cur, &today) {
                f.vals.insert(name.into(), mdy(&d));
                s.reply().values.insert(field.clone(), mdy(&d));
            }
        }
        _ => {}
    }
}

/// Says what is wrong with a new account's name, or "".
pub fn name_error(s: &Session, name: &str) -> String {
    if name.is_empty() {
        return "Type a name for the account, for example “BofA Checking”.".into();
    }
    if s.book.accounts.iter().any(|a| a.name.to_lowercase() == name.to_lowercase()) {
        return format!("There is already an account called “{name}”. Choose another name.");
    }
    String::new()
}

/// `bal` is the balance today (for a card or loan, the amount owed), or None when none was typed. Imports later
/// take transactions dated up to that day as already counted in it.
pub fn create_account(s: &mut Session, name: &str, ty: &str, bal: Option<i64>, acct_no: Option<String>) -> String {
    let t = type_of(ty);
    let id = format!("a{}", s.book.next_id());
    let mut extra = Map::new();
    if bal.is_some() {
        extra.insert("balDate".into(), s.today.clone().into());
    }
    let opening = match bal {
        None => 0,
        Some(b) if is_owed(ty) => -b,
        Some(b) => b,
    };
    s.book.accounts.push(Account { id: id.clone(), group: t.4.into(), name: name.into(), kind: t.2.into(),
        sub: t.3.map(Into::into), opening, note: String::new(), acct_no, closed: false, hidden: false, txns: vec![], extra });
    id
}

/// Reads the account fields back: (name, type, balance), or (message, field) when something is wrong.
pub fn read_account(s: &Session, f: &Form) -> Result<(String, String, Option<i64>), (String, &'static str)> {
    let name = f.val("name").trim().to_string();
    let err = name_error(s, &name);
    if !err.is_empty() {
        return Err((err, "name"));
    }
    let typed = f.val("bal").trim();
    let bal = if typed.is_empty() { None } else {
        Some(parse_amount(typed).ok_or(("Type the balance as a number, for example 1,250.00.".to_string(), "bal"))?)
    };
    Ok((name, f.val("type").to_string(), bal))
}

fn submit(s: &mut Session) {
    let Some(f) = s.ui.form.take() else { return };
    if let FormKind::Import(_) = &f.kind {
        return crate::import::submit(s, f);
    }
    if let FormKind::Rec(_) = &f.kind {
        return crate::reconcile::submit(s, f);
    }
    if let FormKind::Bill(_) = &f.kind {
        return crate::bills::submit(s, f);
    }
    match &f.kind {
        FormKind::NewAccount { for_setup } => {
            let for_setup = *for_setup;
            match read_account(s, &f) {
                Err((msg, field)) => {
                    s.ui.form = Some(f);
                    fail(s, &msg, field);
                }
                Ok((name, ty, bal)) => {
                    s.push_undo(&format!("adding the account “{name}”"));
                    let id = create_account(s, &name, &ty, bal, None);
                    if for_setup {
                        crate::gate::setup_note(s, &format!("Added “{name}”. Add another, or Continue."));
                        return;
                    }
                    s.ui.view = View::Account;
                    s.ui.id = Some(id);
                    s.ui.sel = None;
                    s.ui.filters = Filters::default();
                    s.say(&format!("Added the account “{name}”. Click New to type in a transaction, or Import file… to bring them in from the bank."), true);
                }
            }
        }
        FormKind::Password(kind) => {
            let kind = kind.clone();
            if kind != "on" && !security::pw_matches(&s.book, f.val("cur")) {
                s.ui.form = Some(f);
                return fail(s, "That isn’t your current password. Check that Caps Lock is off, then type it again.", "cur");
            }
            if kind != "off" {
                let err = security::new_pass_error(f.val("pw1"), f.val("pw2"));
                if !err.is_empty() {
                    let field = if err.contains("match") { "pw2" } else { "pw1" };
                    s.ui.form = Some(f);
                    return fail(s, &err, field);
                }
            }
            let pw = (kind != "off").then(|| f.val("pw1").to_string());
            if let Err(e) = crate::gate::keep(s, |st| st.set_password(pw.as_deref())) {
                s.ui.form = Some(f);
                return fail(s, &format!("Couldn’t change the password ({e}). Choose Save to try again."), if kind == "off" { "cur" } else { "pw1" });
            }
            s.book.security.pw_hash = pw.as_deref().map(security::sha256);
            s.say_plain(match kind.as_str() {
                "on" => "Password is on. OpenQuickLedger will ask for it the next time it opens.",
                "change" => "Password changed. Use the new one from now on.",
                _ => "Password is off. OpenQuickLedger opens without asking.",
            });
            s.focus(if kind == "off" { "[data-pw-on]" } else { "[data-pw-change]" }, false);
        }
        FormKind::Import(_) | FormKind::Rec(_) | FormKind::Bill(_) => {}
    }
}

/* ---------- view ---------- */

pub fn select_box(name: &str, opts: &str, extra: &str) -> String {
    format!("<span class=\"control select wide\"><select name=\"form.{name}\" id=\"f-{name}\"{extra}>{opts}</select>\
        <svg class=\"icon\" aria-hidden=\"true\"><use href=\"#i-down\"/></svg></span>")
}

pub fn changed() -> String {
    format!(" data-change-intent=\"{}\"", esc(&serde_json::to_string(&Intent::FormChanged).unwrap()))
}

/// Name, kind of account and balance, as in New account and the import form's "A new account…" (which offers
/// only bank and card kinds).
pub fn account_fields(f: &Form, bank_only: bool) -> String {
    let ty = f.val("type");
    let opts: String = ACCOUNT_TYPES.iter().filter(|t| !bank_only || matches!(t.2, "bank" | "card")).map(|t| format!("<option value=\"{}\"{}>{}</option>", t.0,
        if t.0 == ty { " selected" } else { "" }, esc(t.1))).collect();
    let owed = is_owed(ty);
    format!(r#"
  <label for="f-name">Name</label><input class="field" id="f-name" name="form.name" value="{name}" autocomplete="off"
    placeholder="For example, BofA Checking">
  <label for="f-type">Kind of account</label>{select}
  <div class="form-sub" data-bal-fields>
  <label for="f-bal">{bal_label}</label>
  <input class="field short num" id="f-bal" name="form.bal" value="{bal}" inputmode="decimal" autocomplete="off"
    aria-describedby="f-bal-note">
  <span></span><span class="form-note" id="f-bal-note">{bal_note}</span></div>"#,
        name = esc(f.val("name")), select = select_box("type", &opts, &changed()), bal = esc(f.val("bal")),
        bal_label = if owed { "Amount owed today" } else { "Balance today" },
        bal_note = if owed { "What you owe on it right now. If it has a credit, type it with a minus sign. Leave it empty if nothing." }
            else { "As your bank shows it today. Leave it empty if it is new." })
}

pub fn on(i: &Intent) -> String {
    format!(" data-intent=\"{}\"", esc(&serde_json::to_string(i).unwrap()))
}

pub fn render(s: &Session) -> String {
    let Some(f) = &s.ui.form else { return String::new() };
    let keys = esc(&serde_json::json!({ "Enter": Intent::FormSubmit }).to_string());
    let typed = if f.err.is_empty() { String::new() }
        else { format!(" data-input-intent=\"{}\"", esc(&serde_json::to_string(&Intent::FormChanged).unwrap())) };
    let (head, grid, submit) = match &f.kind {
        FormKind::Import(_) | FormKind::Rec(_) | FormKind::Bill(_) => {
            let (head, body, foot) = match &f.kind {
                FormKind::Bill(k) => crate::bills::render(s, f, k),
                FormKind::Import(k) => crate::import::render(s, f, k),
                FormKind::Rec(k) => crate::reconcile::render(s, f, k),
                _ => unreachable!(),
            };
            return format!(r#"<form novalidate data-keys="{keys}"{typed}><header>{head}</header>{body}
    <p class="form-err" role="alert">{err}</p><footer>{foot}</footer></form>"#, err = esc(&f.err));
        }
        FormKind::NewAccount { .. } => ("<h2 id=\"form-title\">New account</h2>\
            <p>Add a checking, savings or credit card account, or something you own or owe.</p>".to_string(),
            account_fields(f, false), "Add account".to_string()),
        FormKind::Password(kind) => {
            let (title, words) = match kind.as_str() {
                "on" => ("Turn on password", "OpenQuickLedger will ask for it each time it opens. If you forget it, your recovery key still opens your accounts."),
                "change" => ("Change password", "Type the password you use now, then the new one."),
                _ => ("Turn off password", "OpenQuickLedger will open without asking."),
            };
            let ty = if f.val("show") == "true" { "text" } else { "password" };
            let pw = |name: &str, label: &str, auto: &str| format!("<label for=\"f-{name}\">{label}</label>\
                <input class=\"field\" type=\"{ty}\" id=\"f-{name}\" name=\"form.{name}\" value=\"{}\" autocomplete=\"{auto}\">",
                esc(f.val(name)));
            let mut g = String::new();
            if kind != "on" {
                g += &pw("cur", "Current password", "current-password");
            }
            if kind != "off" {
                g += &pw("pw1", "New password", "new-password");
                g += &pw("pw2", "Type it again", "new-password");
                g += &format!("<span></span><label class=\"check\"><input type=\"checkbox\" name=\"form.show\" data-showpw{}{}> Show password</label>",
                    if ty == "text" { " checked" } else { "" }, changed());
            }
            (format!("<h2 id=\"form-title\">{title}</h2><p>{words}</p>"), g, title.to_string())
        }
    };
    format!(r#"<form novalidate data-keys="{keys}"{typed}>
    <header>{head}</header>
    <div class="form-grid">{grid}</div>
    <p class="form-err" role="alert">{err}</p>
    <footer><span class="end"></span><button type="button" class="btn" data-form-cancel{cancel}>Cancel</button>
      <button type="submit" class="btn primary"{submit_i}>{submit}</button></footer></form>"#,
        err = esc(&f.err),
        cancel = on(&Intent::FormCancel), submit_i = on(&Intent::FormSubmit))
}
