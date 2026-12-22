//! Bills: Bill & Income Reminders (scheduled transactions), Mark as Paid / Skip, the reminder form, and the PAID
//! stamp (ticket 04).

use std::collections::BTreeMap;

use crate::controller::{Intent, Request, Session, View};
use crate::format::{add_days, day_name, day_number, esc, iso, m, mdy, norm, parse_amount, parse_date, ymd};
use crate::forms::{self, Form, FormKind};
use crate::menu::MenuId;
use crate::model::{Book, Entered, Reminder, Txn};

pub const REPEATS: [(&str, &str); 7] = [
    ("once", "Only once"),
    ("weekly", "Every week"),
    ("biweekly", "Every 2 weeks"),
    ("monthly", "Every month"),
    ("quarterly", "Every 3 months"),
    ("semiannual", "Every 6 months"),
    ("yearly", "Every year"),
];

// Only one form is open at a time, so the size of the Reminder variant doesn't matter.
#[allow(clippy::large_enum_variant)]
pub enum BillForm {
    /// Mark as Paid, for this reminder.
    Enter(i64),
    /// New Reminder or Edit Series. A new one is not in the book until it is saved.
    Reminder { r: Reminder, is_new: bool, from_register: bool },
}

/// The same day `n` months on, or that month's last day when it is shorter.
pub fn add_months(date: &str, n: i32) -> String {
    add_months_on(date, n, ymd(date).2)
}

/// Day `day` of the month `n` months on, or that month's last day when it is shorter.
fn add_months_on(date: &str, n: i32, day: u32) -> String {
    let (y, m, _) = ymd(date);
    let (ly, lm, last) = ymd(&norm(y, m as i32 + n + 1, 0));
    iso(ly, lm, day.min(last))
}

/// The next due date after `date` for a repeat, or None for "once".
pub fn advance(date: &str, repeat: &str) -> Option<String> {
    advance_on(date, repeat, ymd(date).2)
}

/// Like `advance`, but a monthly or longer bill returns to day `anchor` after a short month.
fn advance_on(date: &str, repeat: &str, anchor: u32) -> Option<String> {
    Some(match repeat {
        "weekly" => add_days(date, 7),
        "biweekly" => add_days(date, 14),
        "monthly" => add_months_on(date, 1, anchor),
        "quarterly" => add_months_on(date, 3, anchor),
        "semiannual" => add_months_on(date, 6, anchor),
        "yearly" => add_months_on(date, 12, anchor),
        _ => return None,
    })
}

fn anchor(r: &Reminder) -> u32 {
    r.anchor.unwrap_or_else(|| ymd(&r.next).2)
}

pub fn set_anchor(r: &mut Reminder) {
    r.anchor = Some(ymd(&r.next).2);
}

/// The reminder's next due date after `r.next`, or None for "once".
pub fn advance_reminder(r: &Reminder) -> Option<String> {
    advance_on(&r.next, &r.repeat, anchor(r))
}

fn days_from(date: &str, today: &str) -> i64 {
    day_number(date) - day_number(today)
}

fn repeat_text(k: &str) -> &'static str {
    REPEATS.iter().find(|r| r.0 == k).map(|r| r.1).unwrap_or("")
}

fn rem_cat(r: &Reminder) -> String {
    match &r.split {
        Some(ls) => format!("Split ({})", ls.len()),
        None if r.cat.is_empty() => "No category".into(),
        None => r.cat.clone(),
    }
}

/* ---------- actions ---------- */

fn rem(s: &Session, rid: i64) -> Option<&Reminder> {
    s.book.reminders.iter().find(|r| r.id == rid)
}

impl Book {
    /// Moves reminder `rid` past its due date: a repeating one to its next date, which it returns; a one-time one is
    /// done and goes.
    pub fn skip_reminder(&mut self, rid: i64) -> Option<String> {
        let i = self.reminders.iter().position(|r| r.id == rid)?;
        let r = &mut self.reminders[i];
        match advance_reminder(r) {
            Some(n) => {
                r.next = n.clone();
                Some(n)
            }
            None => {
                if let Some(q) = self.reminders.remove(i).qid {
                    self.ended_bills.push(q);
                }
                None
            }
        }
    }

    /// Records that `t`, in account `acct`, paid reminder `rid`, and moves the reminder on as Skip does. Returns the
    /// record's id and the reminder's next date.
    pub fn pay_reminder(&mut self, rid: i64, acct: &str, t: &Txn) -> (i64, Option<String>) {
        let payee = self.reminders.iter().find(|r| r.id == rid).map(|r| r.payee.clone()).unwrap_or_default();
        let id = self.next_id();
        self.entered.push(Entered {
            id,
            payee,
            acct: acct.into(),
            date: t.date.clone(),
            amt: t.amt,
            txn_id: t.id,
            extra: Default::default(),
        });
        (id, self.skip_reminder(rid))
    }
}

fn say_bills(s: &mut Session, text: &str) {
    s.say(text, true);
    s.focus(".bills [data-enter], [data-new-rem]", false);
}

fn open(s: &mut Session, k: BillForm) {
    let mut vals = BTreeMap::new();
    let today = s.today.clone();
    match &k {
        BillForm::Enter(rid) => {
            let Some(r) = rem(s, *rid) else { return };
            vals.insert("date".into(), mdy(if r.next < today { &today } else { &r.next }));
            vals.insert("amt".into(), m(r.amt.abs()));
            vals.insert("acct".into(), r.acct.clone());
            vals.insert("cat".into(), r.cat.clone());
        }
        BillForm::Reminder { r, .. } => {
            vals.insert("kind".into(), if r.amt > 0 { "income" } else { "bill" }.into());
            vals.insert("payee".into(), r.payee.clone());
            vals.insert("amt".into(), if r.amt != 0 { m(r.amt.abs()) } else { String::new() });
            vals.insert("acct".into(), r.acct.clone());
            vals.insert("cat".into(), r.cat.clone());
            vals.insert("repeat".into(), r.repeat.clone());
            vals.insert("next".into(), mdy(&r.next));
        }
    }
    s.ui.form = Some(Form { kind: FormKind::Bill(k), vals, err: String::new() });
    s.focus("#form-dlg input:not([type=radio]):not([readonly]), #form-dlg select", true);
}

/// New Reminder…, or Schedule… from a transaction in the register.
pub fn new_reminder(s: &mut Session, from: Option<Txn>) {
    let acct = if s.ui.view == View::Account && s.cur().is_some() {
        s.ui.id.clone()
    } else {
        s.book.accounts.iter().find(|a| !a.closed).map(|a| a.id.clone())
    };
    let Some(acct) = acct.filter(|_| !s.book.accounts.is_empty()) else {
        return say_bills(s, "Add an account first: the reminder needs one to pay from.");
    };
    let mut r = Reminder {
        anchor: None,
        qid: None,
        id: 0,
        payee: String::new(),
        amt: 0,
        acct,
        cat: String::new(),
        repeat: "monthly".into(),
        next: add_months(&s.today, 1),
        split: None,
        extra: Default::default(),
    };
    let from_register = from.is_some();
    if let Some(t) = from {
        r.payee = t.payee;
        r.amt = t.amt;
        r.cat = t.cat;
        r.split = t.split;
        r.next = add_months(&t.date, 1);
    }
    open(s, BillForm::Reminder { r, is_new: true, from_register });
}

fn edit_series(s: &mut Session, rid: i64) {
    if let Some(r) = rem(s, rid).cloned() {
        open(s, BillForm::Reminder { r, is_new: false, from_register: false });
    }
}

fn skip(s: &mut Session, rid: i64) {
    let Some(r) = rem(s, rid).cloned() else { return };
    s.push_undo(&format!("skipping “{}”", r.payee));
    let next = s.book.skip_reminder(rid);
    let text = format!(
        "Skipped “{}” due {}.{}",
        r.payee,
        day_name(&r.next, &s.today),
        next.map(|n| format!(" Next due {}.", day_name(&n, &s.today))).unwrap_or_default()
    );
    say_bills(s, &text);
}

fn goto(s: &mut Session, eid: i64) {
    let Some(e) = s.book.entered.iter().find(|e| e.id == eid) else { return };
    let (acct, id) = (e.acct.clone(), e.txn_id);
    s.open_txn(&acct, id);
}

/// Menu items that act on bills. True when it took the id.
/// Runs a Bills item from the menu; `crate::menu` has checked it applies.
pub fn command(s: &mut Session, id: &MenuId, req: &Request) {
    match *id {
        MenuId::BillEnter(rid) => open(s, BillForm::Enter(rid)),
        MenuId::BillSkip(rid) => skip(s, rid),
        MenuId::BillEdit(rid) => edit_series(s, rid),
        MenuId::BillNew => new_reminder(s, None),
        MenuId::BillPaid => {
            let focused = req.active.as_deref().and_then(|n| n.strip_prefix("bill.")).and_then(|n| n.parse().ok());
            if let Some(rid) = focused.or_else(|| sorted(s).first().map(|r| r.id)) {
                open(s, BillForm::Enter(rid));
            }
        }
        _ => {}
    }
}

/// The Bills screen's actions. True when it took the intent.
pub fn handle(s: &mut Session, i: &Intent) -> bool {
    match i {
        Intent::BillEnter { id } => open(s, BillForm::Enter(*id)),
        Intent::BillSkip { id } => skip(s, *id),
        Intent::BillEdit { id } => edit_series(s, *id),
        Intent::BillNew => new_reminder(s, None),
        Intent::BillGoto { id } => goto(s, *id),
        _ => return false,
    }
    true
}

/// The reminder form's Delete Reminder. True when it took the intent.
pub fn handle_form(s: &mut Session, i: &Intent) -> bool {
    let (Intent::BillDelete, Some(Form { kind: FormKind::Bill(BillForm::Reminder { r, .. }), .. })) = (i, &s.ui.form)
    else {
        return false;
    };
    let rid = r.id;
    let payee =
        s.ui.form
            .as_ref()
            .map(|f| f.val("payee").trim().to_string())
            .filter(|p| !p.is_empty())
            .unwrap_or_else(|| "this payee".into());
    s.push_undo(&format!("deleting the reminder for “{payee}”"));
    s.book.reminders.retain(|r| r.id != rid);
    s.ui.form = None;
    s.say(&format!("Deleted the reminder for “{payee}”."), true);
    s.focus("[data-new-rem]", false);
    true
}

pub fn submit(s: &mut Session, f: Form) {
    let FormKind::Bill(k) = &f.kind else { return };
    let acct = f.val("acct").to_string();
    if s.book.acct(&acct).is_none() {
        return forms::refuse(s, f, "Choose an account.", "acct");
    }
    match k {
        BillForm::Enter(rid) => {
            let Some(r) = rem(s, *rid).cloned() else { return };
            if let Some(a) = s.book.acct(&acct).filter(|a| a.closed) {
                let msg = format!("{} is closed. Reopen it first, or choose another account.", a.name);
                return forms::refuse(s, f, &msg, "acct");
            }
            let Some(date) = parse_date(f.val("date"), &s.today) else {
                return forms::refuse(s, f, "Type the date as month/day/year, for example 12/10/2026.", "date");
            };
            let mag = if r.split.is_some() { Some(r.amt.abs()) } else { parse_amount(f.val("amt")) };
            let Some(mag) = mag.filter(|&v| v > 0) else {
                return forms::refuse(s, f, "Type the amount, for example 68.40.", "amt");
            };
            let cat = if r.split.is_some() { String::new() } else { f.val("cat").trim().to_string() };
            let lines = Txn { cat: cat.clone(), split: r.split.clone(), ..Txn::default() };
            if let Some(e) = s.book.txn_problem(&lines, &acct) {
                return forms::refuse(s, f, &e, "cat");
            }
            let amt = if r.amt > 0 { mag } else { -mag };
            s.push_undo(&format!("marking “{}” as paid", r.payee));
            let ai = s.book.accounts.iter().position(|a| a.id == acct).unwrap();
            let t = Txn {
                id: s.book.next_id(),
                date,
                payee: r.payee.clone(),
                cat,
                amt,
                split: r.split.clone(),
                ..Txn::default()
            };
            s.book.put_txn(ai, t.clone());
            if f.val("future") == "true" {
                if let Some(x) = s.book.reminders.iter_mut().find(|x| x.id == r.id) {
                    x.amt = amt;
                }
            }
            let (eid, next) = s.book.pay_reminder(r.id, &acct, &t);
            s.ui.landing = Some(eid);
            let text = format!(
                "Marked “{}” as paid, {}, in {}.{}",
                r.payee,
                m(mag),
                s.book.accounts[ai].name,
                next.map(|n| format!(" Next due {}.", day_name(&n, &s.today))).unwrap_or_default()
            );
            say_bills(s, &text);
        }
        BillForm::Reminder { r, is_new, from_register } => {
            let (is_new, from_register) = (*is_new, *from_register);
            let payee = f.val("payee").trim().to_string();
            if payee.is_empty() {
                return forms::refuse(s, f, "Type who the payee is.", "payee");
            }
            let mag = if r.split.is_some() { Some(r.amt.abs()) } else { parse_amount(f.val("amt")) };
            let Some(mag) = mag.filter(|&v| v > 0) else {
                return forms::refuse(s, f, "Type the amount, for example 68.40.", "amt");
            };
            let Some(next) = parse_date(f.val("next"), &s.today) else {
                return forms::refuse(s, f, "Type the next due date as month/day/year, for example 1/15/2027.", "next");
            };
            let cat = if r.split.is_some() { String::new() } else { f.val("cat").trim().to_string() };
            if let Some(e) = s.book.xfer_problem(&cat, &acct) {
                return forms::refuse(s, f, &e, "cat");
            }
            s.push_undo(&format!("{} the reminder for “{payee}”", if is_new { "adding" } else { "the change to" }));
            let mut r = r.clone();
            if is_new {
                r.id = s.book.next_id();
            }
            r.payee = payee.clone();
            r.amt = if f.val("kind") == "income" { mag } else { -mag };
            r.acct = acct;
            r.cat = cat;
            r.repeat = f.val("repeat").to_string();
            let moved = is_new || r.next != next;
            r.next = next.clone();
            if moved {
                set_anchor(&mut r);
            }
            let rid = r.id;
            match s.book.reminders.iter_mut().find(|x| x.id == rid) {
                Some(x) => *x = r,
                None => s.book.reminders.push(r),
            }
            s.say(
                &format!(
                    "{} for “{payee}”, next due {}.",
                    if is_new { "Added a reminder" } else { "Saved the reminder" },
                    day_name(&next, &s.today)
                ),
                true,
            );
            if !from_register {
                s.focus(&format!(".bills tr[data-rid=\"{rid}\"] [data-edit-rem]"), false);
            }
        }
    }
}

/* ---------- views ---------- */

fn on(i: &Intent) -> String {
    forms::on(i)
}

fn icon(id: &str) -> String {
    format!("<svg class=\"icon\" aria-hidden=\"true\"><use href=\"#i-{id}\"/></svg>")
}

fn sorted(s: &Session) -> Vec<&Reminder> {
    let mut rs: Vec<&Reminder> = s.book.reminders.iter().collect();
    rs.sort_by(|a, b| a.next.cmp(&b.next).then(a.id.cmp(&b.id)));
    rs
}

fn status(r: &Reminder, today: &str) -> String {
    let n = days_from(&r.next, today);
    match n {
        n if n < 0 => {
            format!("<span class=\"st late\">{}{} day{} late</span>", icon("alert"), -n, if n == -1 { "" } else { "s" })
        }
        0 => format!("<span class=\"st soon\">{}Due today</span>", icon("clock")),
        1 => format!("<span class=\"st soon\">{}Due tomorrow</span>", icon("clock")),
        n if n <= 7 => format!("<span class=\"st soon\">{}Due in {n} days</span>", icon("clock")),
        n => format!("<span class=\"st later\">In {n} days</span>"),
    }
}

pub fn sheet(s: &Session, msg: &str) -> String {
    let t = s.today.as_str();
    let rs = sorted(s);
    let d = |r: &&Reminder| days_from(&r.next, t);
    let sections: [(&str, Vec<&Reminder>); 4] = [
        ("Late", rs.iter().copied().filter(|r| r.next.as_str() < t).collect()),
        ("Due in the next 7 days", rs.iter().copied().filter(|r| r.next.as_str() >= t && d(r) <= 7).collect()),
        ("Due in the next 30 days", rs.iter().copied().filter(|r| d(r) > 7 && d(r) <= 30).collect()),
        ("Later", rs.iter().copied().filter(|r| d(r) > 30).collect()),
    ];
    let next30: Vec<&Reminder> = rs.iter().copied().filter(|r| d(r) <= 30).collect();
    let bills_sum = crate::format::total(next30.iter().filter(|r| r.amt < 0).map(|r| -r.amt));
    let inc_sum = crate::format::total(next30.iter().filter(|r| r.amt > 0).map(|r| r.amt));
    let mut entered: Vec<&Entered> = s.book.entered.iter().filter(|e| e.date.get(..7) == t.get(..7)).collect();
    entered.sort_by(|a, b| b.date.cmp(&a.date).then(b.id.cmp(&a.id)));
    let acct_name = |id: &str| s.book.acct(id).map(|a| a.name.clone()).unwrap_or_default();
    let head = |title: &str, n: usize| {
        format!("<tr class=\"sect\"><td colspan=\"5\"><h2 class=\"label\">{title} <span class=\"count\">{n}</span></h2></td></tr>")
    };
    let plus = |amt: i64| if amt > 0 { "+" } else { "" };
    let row = |r: &Reminder| {
        let sub = [repeat_text(&r.repeat).to_string(), rem_cat(r), acct_name(&r.acct)]
            .iter()
            .filter(|x| !x.is_empty())
            .map(|x| esc(x))
            .collect::<Vec<_>>()
            .join(" · ");
        let payee = esc(&r.payee);
        let name = format!("bill.{}", r.id);
        format!(
            r#"<tr data-rid="{id}" class="{late}" data-context="{ctx}">
      <td class="due">{due}</td>
      <td class="who"><div class="clip">{payee}</div><div class="what">{sub}</div></td>
      <td class="num amt">{plus}{amt}</td>
      <td class="stcell">{st}</td>
      <td class="acts"><button class="btn sm" name="{name}" data-enter="{id}"{enter} aria-label="Mark {payee} as paid">Mark as Paid…</button>
        <button class="btn sm" name="{name}" data-skip="{id}"{skip} aria-label="Skip this {payee} reminder">Skip</button>
        <button class="btn sm quiet" name="{name}" data-edit-rem="{id}"{edit} aria-label="Edit the {payee} series">Edit Series…</button></td></tr>"#,
            id = r.id,
            late = if r.next.as_str() < t { "is-late" } else { "" },
            ctx = esc(&serde_json::to_string(&crate::controller::ContextTarget::Bill(r.id)).unwrap()),
            due = day_name(&r.next, t),
            plus = plus(r.amt),
            amt = m(r.amt.abs()),
            st = status(r, t),
            enter = on(&Intent::BillEnter { id: r.id }),
            skip = on(&Intent::BillSkip { id: r.id }),
            edit = on(&Intent::BillEdit { id: r.id })
        )
    };
    let done = |e: &Entered| {
        let word = if e.amt > 0 { "Received" } else { "Paid" };
        let day = day_name(&e.date, t);
        format!(
            r#"<tr class="entered" data-eid="{id}">
      <td class="due">{day}</td>
      <td class="who"><div class="clip">{payee}</div><div class="what">{acct}</div></td>
      <td class="num amt">{plus}{amt}</td>
      <td class="stcell"><span class="stamp{land}" role="img" aria-label="{word} {day}">{word} {day}</span></td>
      <td class="acts"><button class="linkbtn" data-goto="{id}"{goto}>Show in register</button></td></tr>"#,
            id = e.id,
            payee = esc(&e.payee),
            acct = esc(&acct_name(&e.acct)),
            plus = plus(e.amt),
            amt = m(e.amt.abs()),
            land = if s.ui.landing == Some(e.id) { " land" } else { "" },
            goto = on(&Intent::BillGoto { id: e.id })
        )
    };
    let mut body: String = sections
        .iter()
        .filter(|(_, l)| !l.is_empty())
        .map(|(title, l)| head(title, l.len()) + &l.iter().map(|r| row(r)).collect::<String>())
        .collect();
    if !entered.is_empty() {
        body += &(head("Paid this month", entered.len()) + &entered.iter().map(|e| done(e)).collect::<String>());
    }
    if body.is_empty() {
        body =
            "<tr class=\"empty\"><td colspan=\"5\">No reminders are scheduled. Use New Reminder… to add one.</td></tr>"
                .into();
    }
    format!(
        r#"<header class="sheet-head">
      <div><h1>Bills</h1><div class="sub">Bill &amp; Income Reminders, soonest first</div></div>
      <div class="headbal"><b class="num">${bills}</b><span>Bills in the next 30 days · income {inc}</span></div>
    </header>
    <div class="table-wrap">
      <table class="register bills" aria-label="Bill and income reminders">
        <colgroup><col style="width:138px"><col><col style="width:112px"><col style="width:160px"><col style="width:344px"></colgroup>
        <thead><tr><th scope="col">Due</th><th scope="col">Payee</th><th scope="col" class="num">Amount</th><th scope="col">Status</th>
          <th scope="col"><span class="sr">Actions</span></th></tr></thead>
        <tbody>{body}</tbody>
      </table>
    </div>
    <footer class="toolbar" aria-label="Bills actions">
      <button class="btn primary" data-new-rem{new_i}>{plus_i} New Reminder…</button>
      <span class="msg" id="msg" role="status" aria-live="polite">{msg}</span>
    </footer>"#,
        bills = m(bills_sum),
        inc = m(inc_sum),
        new_i = on(&Intent::BillNew),
        plus_i = icon("plus")
    )
}

fn acct_options(s: &Session, sel: &str) -> String {
    s.book
        .accounts
        .iter()
        .filter(|a| !a.closed || a.id == sel)
        .map(|a| {
            format!(
                "<option value=\"{}\"{}>{}</option>",
                esc(&a.id),
                if a.id == sel { " selected" } else { "" },
                esc(&a.name)
            )
        })
        .collect()
}

/// (header, body, footer) of a bill form.
pub fn render(s: &Session, f: &Form, k: &BillForm) -> (String, String, String) {
    let cancel =
        format!("<button type=\"button\" class=\"btn\" data-form-cancel{}>Cancel</button>", on(&Intent::FormCancel));
    let ok = |words: &str| {
        format!("<button type=\"submit\" class=\"btn primary\"{}>{words}</button>", on(&Intent::FormSubmit))
    };
    let input = |name: &str, class: &str, extra: &str| {
        format!("<input class=\"field{class}\" id=\"f-{name}\" name=\"form.{name}\" value=\"{}\"{extra} autocomplete=\"off\">",
        esc(f.val(name)))
    };
    let date_keys = format!(" data-datekeys=\"{}\"", crate::views::DATE_KEYS);
    let cat = |split: &Option<Vec<crate::model::Line>>| match split {
        Some(ls) => format!("<span class=\"form-static\">Split ({})</span>", ls.len()),
        None => input("cat", "", " list=\"cat-list\""),
    };
    let readonly = |split: bool| if split { " inputmode=\"decimal\" readonly" } else { " inputmode=\"decimal\"" };
    match k {
        BillForm::Enter(rid) => {
            let Some(r) = rem(s, *rid) else { return Default::default() };
            let income = r.amt > 0;
            let below = match &r.split {
                Some(ls) => format!("<p class=\"form-note\">This bill is split ({} lines). Change the lines in the register after entering it.</p>", ls.len()),
                None => format!("<label class=\"check\"><input type=\"checkbox\" name=\"form.future\"{}> Use this amount for future {} too</label>",
                    if f.val("future") == "true" { " checked" } else { "" }, if income { "deposits" } else { "bills" }),
            };
            (format!("<h2 id=\"form-title\">Mark as Paid: {}</h2><p>Records it in the register. Change anything that is different this time.</p>", esc(&r.payee)),
             format!("<div class=\"form-grid\"><label for=\"f-date\">Date</label>{}\
                <label for=\"f-amt\">Amount</label><div>{}{below}</div>\
                <label for=\"f-acct\">{}</label>{}<label for=\"f-cat\">Category</label>{}</div>",
                input("date", " short", &date_keys), input("amt", " short num", readonly(r.split.is_some())),
                if income { "Into account" } else { "From account" }, forms::select_box("acct", &acct_options(s, f.val("acct")), ""),
                cat(&r.split)),
             format!("<span class=\"end\"></span>{cancel}{}", ok("Mark as Paid")))
        }
        BillForm::Reminder { r, is_new, .. } => {
            let kind = f.val("kind");
            let radio = |v: &str, text: &str| {
                format!("<label class=\"seg-opt\"><input type=\"radio\" name=\"form.kind\" value=\"{v}\"{}><span>{text}</span></label>",
                if kind == v { " checked" } else { "" })
            };
            let repeat = f.val("repeat");
            let repeats: String = REPEATS
                .iter()
                .map(|(v, t)| {
                    format!("<option value=\"{v}\"{}>{t}</option>", if *v == repeat { " selected" } else { "" })
                })
                .collect();
            let note = r
                .split
                .as_ref()
                .map(|ls| {
                    format!("<p class=\"form-note\">Split into {} lines; the amount is their total.</p>", ls.len())
                })
                .unwrap_or_default();
            (
                if *is_new {
                    "<h2 id=\"form-title\">New Reminder</h2><p>A bill or income that repeats. It shows in Bills until you mark it as paid or skip it.</p>".into()
                } else {
                    format!(
                        "<h2 id=\"form-title\">Edit Series: {}</h2><p>Changes apply from the next due date.</p>",
                        esc(&r.payee)
                    )
                },
                format!(
                    "<div class=\"form-grid\"><span class=\"lbl\" id=\"kind-l\">This is</span>\
                <div class=\"seg-radio\" role=\"radiogroup\" aria-labelledby=\"kind-l\">{}{}</div>\
                <label for=\"f-payee\">Payee</label>{}\
                <label for=\"f-amt\">Amount</label><div>{}{note}</div>\
                <label for=\"f-acct\">Account</label>{}<label for=\"f-cat\">Category</label>{}\
                <label for=\"f-repeat\">Repeats</label>{}<label for=\"f-next\">Next due</label>{}</div>",
                    radio("bill", "A bill (money out)"),
                    radio("income", "Income (money in)"),
                    input("payee", "", " list=\"payee-list\""),
                    input("amt", " short num", readonly(r.split.is_some())),
                    forms::select_box("acct", &acct_options(s, f.val("acct")), ""),
                    cat(&r.split),
                    forms::select_box("repeat", &repeats, ""),
                    input("next", " short", &date_keys)
                ),
                format!(
                    "{}<span class=\"end\"></span>{cancel}{}",
                    if *is_new {
                        String::new()
                    } else {
                        format!(
                            "<button type=\"button\" class=\"btn danger\" data-del-rem{}>Delete Reminder</button>",
                            on(&Intent::BillDelete)
                        )
                    },
                    ok("Save Reminder")
                ),
            )
        }
    }
}

#[cfg(test)]
mod tests;
