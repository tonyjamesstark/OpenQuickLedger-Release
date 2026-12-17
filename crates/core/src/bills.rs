//! Bills: Bill & Income Reminders (scheduled transactions), Mark as Paid / Skip, the reminder form, and the PAID
//! stamp (ticket 04).

use std::collections::BTreeMap;

use crate::controller::{Intent, Request, Session, View};
use crate::format::{add_days, day_name, day_number, esc, iso, m, mdy, norm, parse_amount, parse_date, ymd};
use crate::forms::{self, Form, FormKind};
use crate::model::{is_xfer, xfer_target, Entered, Filters, Reminder, Txn};

pub const REPEATS: [(&str, &str); 7] = [("once", "Only once"), ("weekly", "Every week"), ("biweekly", "Every 2 weeks"),
    ("monthly", "Every month"), ("quarterly", "Every 3 months"), ("semiannual", "Every 6 months"), ("yearly", "Every year")];

pub enum BillForm {
    /// Mark as Paid, for this reminder.
    Enter(i64),
    /// New Reminder or Edit Series. A new one is not in the book until it is saved.
    Reminder { r: Reminder, is_new: bool, from_register: bool },
}

/// The same day `n` months on, or that month's last day when it is shorter.
pub fn add_months(date: &str, n: i32) -> String {
    let (y, m, d) = ymd(date);
    let (ly, lm, last) = ymd(&norm(y, m as i32 + n + 1, 0));
    iso(ly, lm, d.min(last))
}

/// The next due date after `date` for a repeat, or None for "once".
pub fn advance(date: &str, repeat: &str) -> Option<String> {
    Some(match repeat {
        "weekly" => add_days(date, 7),
        "biweekly" => add_days(date, 14),
        "monthly" => add_months(date, 1),
        "quarterly" => add_months(date, 3),
        "semiannual" => add_months(date, 6),
        "yearly" => add_months(date, 12),
        _ => return None,
    })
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

/// After paying or skipping: a one-time reminder is done, a repeating one moves to its next date.
fn advance_or_remove(s: &mut Session, rid: i64) -> Option<String> {
    let i = s.book.reminders.iter().position(|r| r.id == rid)?;
    let r = &mut s.book.reminders[i];
    match advance(&r.next, &r.repeat) {
        Some(n) => {
            r.next = n.clone();
            Some(n)
        }
        None => {
            s.book.reminders.remove(i);
            None
        }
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
    let acct = if s.ui.view == View::Account && s.cur().is_some() { s.ui.id.clone() }
        else { s.book.accounts.iter().find(|a| !a.closed).map(|a| a.id.clone()) };
    let Some(acct) = acct.filter(|_| !s.book.accounts.is_empty()) else {
        return say_bills(s, "Add an account first: the reminder needs one to pay from.");
    };
    let mut r = Reminder { id: 0, payee: String::new(), amt: 0, acct, cat: String::new(), repeat: "monthly".into(),
        next: add_months(&s.today, 1), split: None, extra: Default::default() };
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
    let next = advance_or_remove(s, rid);
    let text = format!("Skipped “{}” due {}.{}", r.payee, day_name(&r.next, &s.today),
        next.map(|n| format!(" Next due {}.", day_name(&n, &s.today))).unwrap_or_default());
    say_bills(s, &text);
}

fn goto(s: &mut Session, eid: i64) {
    let Some(e) = s.book.entered.iter().find(|e| e.id == eid) else { return };
    s.ui.view = View::Account;
    s.ui.id = Some(e.acct.clone());
    s.ui.sel = Some(e.txn_id);
    s.ui.msg = None;
    s.ui.filters = Filters::default();
    s.focus_row();
}

/// Menu items that act on bills. True when it took the id.
pub fn command(s: &mut Session, id: &str, req: &Request) -> bool {
    let picked = |pre: &str| id.strip_prefix(pre).and_then(|n| n.parse::<i64>().ok());
    if let Some(rid) = picked("bill-enter:") {
        open(s, BillForm::Enter(rid));
    } else if let Some(rid) = picked("bill-skip:") {
        skip(s, rid);
    } else if let Some(rid) = picked("bill-edit:") {
        edit_series(s, rid);
    } else if id == "bill-new" {
        new_reminder(s, None);
    } else if id == "bill-paid" {
        if s.ui.view != View::Bills {
            s.say_plain("Open Bills first, then choose the bill to mark as paid.");
        } else {
            let focused = req.active.as_deref().and_then(|n| n.strip_prefix("bill.")).and_then(|n| n.parse().ok());
            match focused.or_else(|| sorted(s).first().map(|r| r.id)) {
                Some(rid) => open(s, BillForm::Enter(rid)),
                None => s.say_plain("No bills are waiting."),
            }
        }
    } else {
        return false;
    }
    true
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
    let (Intent::BillDelete, Some(Form { kind: FormKind::Bill(BillForm::Reminder { r, .. }), .. })) = (i, &s.ui.form) else { return false };
    let rid = r.id;
    let payee = s.ui.form.as_ref().map(|f| f.val("payee").trim().to_string()).filter(|p| !p.is_empty())
        .unwrap_or_else(|| "this payee".into());
    s.push_undo(&format!("deleting the reminder for “{payee}”"));
    s.book.reminders.retain(|r| r.id != rid);
    s.ui.form = None;
    s.say(&format!("Deleted the reminder for “{payee}”."), true);
    s.focus("[data-new-rem]", false);
    true
}

/// Says what is wrong with a transfer category for account `acct`, or None.
fn xfer_error(s: &Session, cat: &str, acct: &str) -> Option<String> {
    let to = xfer_target(cat).filter(|_| is_xfer(cat))?;
    s.book.acct_by_name(to).is_none_or(|x| x.id == acct)
        .then(|| format!("There is no other account called “{to}”. Choose one from the list."))
}

pub fn submit(s: &mut Session, f: Form) {
    let FormKind::Bill(k) = &f.kind else { return };
    let back = |s: &mut Session, f: Form, msg: &str, field: &str| {
        s.ui.form = Some(f);
        forms::fail(s, msg, field);
    };
    let acct = f.val("acct").to_string();
    if s.book.acct(&acct).is_none() {
        return back(s, f, "Choose an account.", "acct");
    }
    match k {
        BillForm::Enter(rid) => {
            let Some(r) = rem(s, *rid).cloned() else { return };
            let Some(date) = parse_date(f.val("date"), &s.today) else {
                return back(s, f, "Type the date as month/day/year, for example 12/10/2026.", "date");
            };
            let mag = if r.split.is_some() { Some(r.amt.abs()) } else { parse_amount(f.val("amt")) };
            let Some(mag) = mag.filter(|&v| v > 0) else { return back(s, f, "Type the amount, for example 68.40.", "amt") };
            let cat = if r.split.is_some() { String::new() } else { f.val("cat").trim().to_string() };
            if let Some(e) = xfer_error(s, &cat, &acct) {
                return back(s, f, &e, "cat");
            }
            let amt = if r.amt > 0 { mag } else { -mag };
            s.push_undo(&format!("marking “{}” as paid", r.payee));
            let id = s.book.next_id();
            let ai = s.book.accounts.iter().position(|a| a.id == acct).unwrap();
            s.book.accounts[ai].txns.push(Txn { id, date: date.clone(), num: String::new(), payee: r.payee.clone(), cat, amt,
                clr: String::new(), hand: false, link: None, memo: String::new(), split: r.split.clone(), unrev: None, dl: None,
                bank: None, fitid: None, extra: Default::default() });
            s.book.sync_transfer(ai, id);
            s.book.accounts[ai].sort_txns();
            let eid = s.book.next_id();
            s.book.entered.push(Entered { id: eid, payee: r.payee.clone(), acct: acct.clone(), date, amt, txn_id: id,
                extra: Default::default() });
            s.ui.landing = Some(eid);
            if f.val("future") == "true" {
                if let Some(x) = s.book.reminders.iter_mut().find(|x| x.id == r.id) {
                    x.amt = amt;
                }
            }
            let next = advance_or_remove(s, r.id);
            let text = format!("Marked “{}” as paid, {}, in {}.{}", r.payee, m(mag), s.book.accounts[ai].name,
                next.map(|n| format!(" Next due {}.", day_name(&n, &s.today))).unwrap_or_default());
            say_bills(s, &text);
        }
        BillForm::Reminder { r, is_new, from_register } => {
            let (is_new, from_register) = (*is_new, *from_register);
            let payee = f.val("payee").trim().to_string();
            if payee.is_empty() {
                return back(s, f, "Type who the payee is.", "payee");
            }
            let mag = if r.split.is_some() { Some(r.amt.abs()) } else { parse_amount(f.val("amt")) };
            let Some(mag) = mag.filter(|&v| v > 0) else { return back(s, f, "Type the amount, for example 68.40.", "amt") };
            let Some(next) = parse_date(f.val("next"), &s.today) else {
                return back(s, f, "Type the next due date as month/day/year, for example 1/15/2027.", "next");
            };
            let cat = if r.split.is_some() { String::new() } else { f.val("cat").trim().to_string() };
            if let Some(e) = xfer_error(s, &cat, &acct) {
                return back(s, f, &e, "cat");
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
            r.next = next.clone();
            let rid = r.id;
            match s.book.reminders.iter_mut().find(|x| x.id == rid) {
                Some(x) => *x = r,
                None => s.book.reminders.push(r),
            }
            s.say(&format!("{} for “{payee}”, next due {}.", if is_new { "Added a reminder" } else { "Saved the reminder" },
                day_name(&next, &s.today)), true);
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
        n if n < 0 => format!("<span class=\"st late\">{}{} day{} late</span>", icon("alert"), -n, if n == -1 { "" } else { "s" }),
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
    let head = |title: &str, n: usize| format!("<tr class=\"sect\"><td colspan=\"5\"><h2 class=\"label\">{title} <span class=\"count\">{n}</span></h2></td></tr>");
    let plus = |amt: i64| if amt > 0 { "+" } else { "" };
    let row = |r: &Reminder| {
        let sub = [repeat_text(&r.repeat).to_string(), rem_cat(r), acct_name(&r.acct)].iter().filter(|x| !x.is_empty())
            .map(|x| esc(x)).collect::<Vec<_>>().join(" · ");
        let payee = esc(&r.payee);
        let name = format!("bill.{}", r.id);
        format!(r#"<tr data-rid="{id}" class="{late}" data-context="{ctx}">
      <td class="due">{due}</td>
      <td class="who"><div class="clip">{payee}</div><div class="what">{sub}</div></td>
      <td class="num amt">{plus}{amt}</td>
      <td class="stcell">{st}</td>
      <td class="acts"><button class="btn sm" name="{name}" data-enter="{id}"{enter} aria-label="Mark {payee} as paid">Mark as Paid…</button>
        <button class="btn sm" name="{name}" data-skip="{id}"{skip} aria-label="Skip this {payee} reminder">Skip</button>
        <button class="btn sm quiet" name="{name}" data-edit-rem="{id}"{edit} aria-label="Edit the {payee} series">Edit Series…</button></td></tr>"#,
            id = r.id, late = if r.next.as_str() < t { "is-late" } else { "" },
            ctx = esc(&serde_json::to_string(&crate::controller::ContextTarget::Bill(r.id)).unwrap()),
            due = day_name(&r.next, t), plus = plus(r.amt), amt = m(r.amt.abs()), st = status(r, t),
            enter = on(&Intent::BillEnter { id: r.id }), skip = on(&Intent::BillSkip { id: r.id }), edit = on(&Intent::BillEdit { id: r.id }))
    };
    let done = |e: &Entered| {
        let word = if e.amt > 0 { "Received" } else { "Paid" };
        let day = day_name(&e.date, t);
        format!(r#"<tr class="entered" data-eid="{id}">
      <td class="due">{day}</td>
      <td class="who"><div class="clip">{payee}</div><div class="what">{acct}</div></td>
      <td class="num amt">{plus}{amt}</td>
      <td class="stcell"><span class="stamp{land}" role="img" aria-label="{word} {day}">{word} {day}</span></td>
      <td class="acts"><button class="linkbtn" data-goto="{id}"{goto}>Show in register</button></td></tr>"#,
            id = e.id, payee = esc(&e.payee), acct = esc(&acct_name(&e.acct)), plus = plus(e.amt), amt = m(e.amt.abs()),
            land = if s.ui.landing == Some(e.id) { " land" } else { "" }, goto = on(&Intent::BillGoto { id: e.id }))
    };
    let mut body: String = sections.iter().filter(|(_, l)| !l.is_empty())
        .map(|(title, l)| head(title, l.len()) + &l.iter().map(|r| row(r)).collect::<String>()).collect();
    if !entered.is_empty() {
        body += &(head("Paid this month", entered.len()) + &entered.iter().map(|e| done(e)).collect::<String>());
    }
    if body.is_empty() {
        body = "<tr class=\"empty\"><td colspan=\"5\">No reminders are scheduled. Use New Reminder… to add one.</td></tr>".into();
    }
    format!(r#"<header class="sheet-head">
      <div><h1>Bills</h1><div class="sub">Bill &amp; Income Reminders, soonest first</div></div>
      <div class="headbal"><b class="num">${bills}</b><span>Bills in the next 30 days · income {inc}</span></div>
    </header>
    <div class="table-wrap">
      <table class="register bills" aria-label="Bill and income reminders">
        <colgroup><col style="width:136px"><col><col style="width:124px"><col style="width:168px"><col style="width:262px"></colgroup>
        <thead><tr><th scope="col">Due</th><th scope="col">Payee</th><th scope="col" class="num">Amount</th><th scope="col">Status</th>
          <th scope="col"><span class="sr">Actions</span></th></tr></thead>
        <tbody>{body}</tbody>
      </table>
    </div>
    <footer class="toolbar" aria-label="Bills actions">
      <button class="btn primary" data-new-rem{new_i}>{plus_i} New Reminder…</button>
      <span class="msg" id="msg" role="status" aria-live="polite">{msg}</span>
    </footer>"#,
        bills = m(bills_sum), inc = m(inc_sum), new_i = on(&Intent::BillNew), plus_i = icon("plus"))
}

fn acct_options(s: &Session, sel: &str) -> String {
    s.book.accounts.iter().filter(|a| !a.closed || a.id == sel).map(|a| format!("<option value=\"{}\"{}>{}</option>",
        esc(&a.id), if a.id == sel { " selected" } else { "" }, esc(&a.name))).collect()
}

/// (header, body, footer) of a bill form.
pub fn render(s: &Session, f: &Form, k: &BillForm) -> (String, String, String) {
    let cancel = format!("<button type=\"button\" class=\"btn\" data-form-cancel{}>Cancel</button>", on(&Intent::FormCancel));
    let ok = |words: &str| format!("<button type=\"submit\" class=\"btn primary\"{}>{words}</button>", on(&Intent::FormSubmit));
    let input = |name: &str, class: &str, extra: &str| format!("<input class=\"field{class}\" id=\"f-{name}\" name=\"form.{name}\" value=\"{}\"{extra} autocomplete=\"off\">",
        esc(f.val(name)));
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
            let radio = |v: &str, text: &str| format!("<label class=\"seg-opt\"><input type=\"radio\" name=\"form.kind\" value=\"{v}\"{}><span>{text}</span></label>",
                if kind == v { " checked" } else { "" });
            let repeat = f.val("repeat");
            let repeats: String = REPEATS.iter().map(|(v, t)| format!("<option value=\"{v}\"{}>{t}</option>", if *v == repeat { " selected" } else { "" })).collect();
            let note = r.split.as_ref().map(|ls| format!("<p class=\"form-note\">Split into {} lines; the amount is their total.</p>", ls.len())).unwrap_or_default();
            (if *is_new { "<h2 id=\"form-title\">New Reminder</h2><p>A bill or income that repeats. It shows in Bills until you mark it as paid or skip it.</p>".into() }
                else { format!("<h2 id=\"form-title\">Edit Series: {}</h2><p>Changes apply from the next due date.</p>", esc(&r.payee)) },
             format!("<div class=\"form-grid\"><span class=\"lbl\" id=\"kind-l\">This is</span>\
                <div class=\"seg-radio\" role=\"radiogroup\" aria-labelledby=\"kind-l\">{}{}</div>\
                <label for=\"f-payee\">Payee</label>{}\
                <label for=\"f-amt\">Amount</label><div>{}{note}</div>\
                <label for=\"f-acct\">Account</label>{}<label for=\"f-cat\">Category</label>{}\
                <label for=\"f-repeat\">Repeats</label>{}<label for=\"f-next\">Next due</label>{}</div>",
                radio("bill", "A bill (money out)"), radio("income", "Income (money in)"), input("payee", "", " list=\"payee-list\""),
                input("amt", " short num", readonly(r.split.is_some())), forms::select_box("acct", &acct_options(s, f.val("acct")), ""),
                cat(&r.split), forms::select_box("repeat", &repeats, ""), input("next", " short", &date_keys)),
             format!("{}<span class=\"end\"></span>{cancel}{}",
                if *is_new { String::new() } else { format!("<button type=\"button\" class=\"btn danger\" data-del-rem{}>Delete Reminder</button>", on(&Intent::BillDelete)) },
                ok("Save Reminder")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months_keep_the_day_or_end_the_month() {
        assert_eq!(add_months("2026-01-31", 1), "2026-02-28");
        assert_eq!(add_months("2026-12-06", 1), "2027-01-06");
        assert_eq!(advance("2026-11-30", "quarterly").as_deref(), Some("2027-02-28"));
        assert_eq!(advance("2026-12-01", "once"), None);
    }

    #[test]
    fn paid_with_a_new_amount_for_the_future() {
        use crate::controller::tests::{go, sample, with};
        let mut s = sample();
        let rid = s.book.reminders.iter().find(|r| r.payee == "City Water").unwrap().id;
        go(&mut s, Intent::BillEnter { id: rid });
        assert_eq!(s.ui.form.as_ref().unwrap().val("date"), "12/10/2026");
        with(&mut s, Intent::FormSubmit, &[("form.amt", "71.25"), ("form.future", "true")]);
        assert_eq!(s.ui.msg.as_ref().unwrap().text,
            "Marked “City Water” as paid, 71.25, in BofA Checking. Next due Jan 6, 2027.");
        let r = s.book.reminders.iter().find(|r| r.id == rid).unwrap();
        assert_eq!((r.amt, r.next.as_str()), (-7125, "2027-01-06"));
        go(&mut s, Intent::BillSkip { id: rid });
        assert_eq!(s.book.reminders.iter().find(|r| r.id == rid).unwrap().next, "2027-02-06");
    }

    use crate::controller::tests::{go, sample, with};

    fn menu(s: &mut Session, id: &str) {
        go(s, Intent::Menu { id: id.into() });
    }

    #[test]
    fn a_one_time_bill_is_gone_once_skipped() {
        let mut s = sample();
        let rid = s.book.reminders[0].id;
        s.book.reminders[0].repeat = "once".into();
        go(&mut s, Intent::BillSkip { id: rid });
        assert!(s.book.reminders.iter().all(|r| r.id != rid));
    }

    #[test]
    fn a_reminder_needs_an_account_to_pay_from() {
        let mut s = sample();
        s.book.accounts.clear();
        menu(&mut s, "bill-new");
        assert!(s.ui.form.is_none());
        assert_eq!(s.ui.msg.as_ref().unwrap().text, "Add an account first: the reminder needs one to pay from.");
    }

    #[test]
    fn mark_as_paid_needs_bills_open_and_a_bill_waiting() {
        let mut s = sample();
        menu(&mut s, "bill-paid");
        assert_eq!(s.ui.msg.as_ref().unwrap().text, "Open Bills first, then choose the bill to mark as paid.");
        menu(&mut s, "view-bills");
        s.book.reminders.clear();
        menu(&mut s, "bill-paid");
        assert!(s.ui.form.is_none());
        assert_eq!(s.ui.msg.as_ref().unwrap().text, "No bills are waiting.");
    }

    #[test]
    fn paying_a_bill_refuses_a_bad_date_or_a_transfer_to_its_own_account() {
        let mut s = sample();
        let rid = s.book.reminders.iter().find(|r| r.payee == "City Water").unwrap().id;
        go(&mut s, Intent::BillEnter { id: rid });
        let r = with(&mut s, Intent::FormSubmit, &[("form.date", "12/40/2026")]);
        assert_eq!(s.ui.form.as_ref().unwrap().err, "Type the date as month/day/year, for example 12/10/2026.");
        assert_eq!(r.invalid.as_deref(), Some("form.date"));
        let r = with(&mut s, Intent::FormSubmit, &[("form.date", "12/10/2026"), ("form.cat", "Transfer: BofA Checking")]);
        assert_eq!(s.ui.form.as_ref().unwrap().err, "There is no other account called “BofA Checking”. Choose one from the list.");
        assert_eq!(r.invalid.as_deref(), Some("form.cat"));
        assert_eq!(s.book.reminders.iter().find(|r| r.id == rid).unwrap().next, "2026-12-06", "not paid");
    }

    #[test]
    fn edit_series_refuses_a_bad_next_date_or_an_unknown_account() {
        let mut s = sample();
        let before = s.book.reminders.iter().find(|r| r.payee == "AT&T").unwrap().clone();
        menu(&mut s, &format!("bill-edit:{}", before.id));
        assert!(matches!(&s.ui.form.as_ref().unwrap().kind, FormKind::Bill(BillForm::Reminder { is_new: false, .. })));
        with(&mut s, Intent::FormSubmit, &[("form.next", "soon")]);
        assert_eq!(s.ui.form.as_ref().unwrap().err, "Type the next due date as month/day/year, for example 1/15/2027.");
        with(&mut s, Intent::FormSubmit, &[("form.next", "1/10/2027"), ("form.cat", "Transfer: Swiss Bank")]);
        assert_eq!(s.ui.form.as_ref().unwrap().err, "There is no other account called “Swiss Bank”. Choose one from the list.");
        assert_eq!(s.book.reminders.iter().find(|r| r.id == before.id).unwrap().cat, before.cat);
    }
}
