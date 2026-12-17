//! Reconcile (ticket 05; Quicken 2017's words): the statement step, the Clr list with a running difference, and
//! finishing. A reconcile in progress is kept on the account as "recon"; the last one finished as "lastRec".

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::bills::add_months;
use crate::controller::{Intent, Session, View};
use crate::format::{day_name, esc, m, mdy, parse_amount, parse_date};
use crate::forms::{self, Form, FormKind};
use crate::model::{is_xfer, xfer_target, Account, Txn};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Recon {
    pub date: String,
    /// The statement's ending balance, signed as the register's.
    pub bal: i64,
    /// The interest and fee transactions the statement step added: "int" or "fee" -> id.
    #[serde(default)]
    pub added: BTreeMap<String, i64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct LastRec {
    pub date: String,
    pub bal: i64,
}

/// The RECONCILED stamp by the account's name, shown while the message that finished it is.
pub struct Stamp {
    pub acct: String,
    pub msg: String,
    /// The first time it is drawn it lands (an animation).
    pub land: bool,
}

pub enum RecForm {
    Statement,
    /// Add Missing Transaction (None) or Edit one in the list.
    Txn(Option<i64>),
    NotBalanced { diff: i64 },
}

struct Words {
    plus: &'static str,
    minus: &'static str,
    out_kind: &'static str,
    in_kind: &'static str,
    /// key, label, payee, category, sign.
    extras: [(&'static str, &'static str, &'static str, &'static str, i64); 2],
}

fn words(a: &Account) -> Words {
    if a.kind == "card" {
        Words { plus: "Charges", minus: "Payments and credits", out_kind: "A charge", in_kind: "A payment or credit",
            extras: [("int", "Interest charged", "Interest charge", "Interest Paid", -1), ("fee", "Fees charged", "Card fee", "Bank Fees", -1)] }
    } else {
        Words { plus: "Deposits", minus: "Payments and checks", out_kind: "A payment", in_kind: "A deposit",
            extras: [("int", "Interest earned", "Interest earned", "Income: Interest", 1), ("fee", "Service charges", "Service charge", "Bank Fees", -1)] }
    }
}

/// A card's statement shows what is owed as a positive number.
fn sign(a: &Account) -> i64 {
    if a.kind == "card" { -1 } else { 1 }
}

pub fn recon(a: &Account) -> Option<Recon> {
    serde_json::from_value(a.extra.get("recon")?.clone()).ok()
}

pub fn last_rec(a: &Account) -> Option<LastRec> {
    serde_json::from_value(a.extra.get("lastRec")?.clone()).ok()
}

fn reconciled_bal(a: &Account) -> i64 {
    crate::format::total(std::iter::once(a.opening).chain(a.txns.iter().filter(|t| t.clr == "R").map(|t| t.amt)))
}

struct Figures<'a> {
    open: Vec<&'a Txn>,
    adds: (usize, i64),
    subs: (usize, i64),
    prev: i64,
    ticked_bal: i64,
    stmt: i64,
    diff: i64,
}

fn figures<'a>(a: &'a Account, r: &Recon) -> Figures<'a> {
    let s = sign(a);
    let open: Vec<&Txn> = a.txns.iter().filter(|t| t.clr != "R").collect();
    let sum = |want: i64| {
        let xs: Vec<&&Txn> = open.iter().filter(|t| t.clr == "c" && (s * t.amt).signum() == want).collect();
        (xs.len(), crate::format::total(xs.iter().map(|t| t.amt.abs())))
    };
    let ticked_bal = s * a.cleared();
    Figures { adds: sum(1), subs: sum(-1), prev: s * reconciled_bal(a), ticked_bal, stmt: s * r.bal,
        diff: crate::format::total([s * r.bal, -ticked_bal]), open }
}

fn cur_rec(s: &Session) -> Option<(usize, Recon)> {
    let ai = s.cur_index()?;
    Some((ai, recon(&s.book.accounts[ai])?))
}

/* ---------- actions ---------- */

/// Reconcile…: the statement step, or back to the reconcile in progress.
pub fn start(s: &mut Session) {
    let Some(a) = s.cur().filter(|_| s.ui.view == View::Account) else {
        return s.say_plain("Open an account’s register first: click it on the left.");
    };
    if a.closed {
        return s.say_plain("This account is closed. Click Reopen account above if you need to reconcile it.");
    }
    if recon(a).is_none() {
        return open_form(s, RecForm::Statement);
    }
    s.ui.view = View::Reconcile;
    s.say_plain("Carrying on with the reconcile you started. Your cleared marks were kept.");
    s.focus(".rtick", false);
}

fn open_form(s: &mut Session, k: RecForm) {
    let Some(ai) = s.cur_index() else { return };
    let a = &s.book.accounts[ai];
    let mut vals = BTreeMap::new();
    let r = recon(a);
    let focus = match &k {
        RecForm::Statement => {
            let date = match (&r, last_rec(a)) {
                (Some(r), _) => r.date.clone(),
                (None, Some(l)) => add_months(&l.date, 1),
                _ => s.today.clone(),
            };
            vals.insert("date".into(), mdy(&date));
            if let Some(r) = &r {
                vals.insert("bal".into(), m(sign(a) * r.bal));
                for (k, id) in &r.added {
                    if let Some(t) = a.txn(*id) {
                        vals.insert(k.clone(), m(t.amt.abs()));
                    }
                }
            }
            "#form-dlg input"
        }
        RecForm::Txn(id) => {
            let t = id.and_then(|id| a.txn(id));
            vals.insert("kind".into(), if t.is_some_and(|t| t.amt > 0) { "in" } else { "out" }.into());
            vals.insert("date".into(), mdy(&t.map(|t| t.date.clone()).or(r.map(|r| r.date)).unwrap_or_else(|| s.today.clone())));
            if let Some(t) = t {
                vals.insert("payee".into(), t.payee.clone());
                vals.insert("cat".into(), t.cat.clone());
                vals.insert("amt".into(), m(t.amt.abs()));
            }
            "#form-dlg [name=\"form.payee\"]"
        }
        RecForm::NotBalanced { .. } => "#form-dlg [type=submit]",
    };
    s.ui.form = Some(Form { kind: FormKind::Rec(k), vals, err: String::new() });
    s.focus(focus, false);
}

fn toggle(s: &mut Session, id: i64) {
    let Some(ai) = s.cur_index() else { return };
    let Some(t) = s.book.accounts[ai].txn(id) else { return };
    if t.clr == "R" {
        return;
    }
    s.push_undo(&format!("the cleared mark on “{}”", t.payee));
    let t = s.book.accounts[ai].txns.iter_mut().find(|t| t.id == id).unwrap();
    t.clr = if t.clr.is_empty() { "c".into() } else { String::new() };
    s.ui.msg = None;
    s.focus(&format!("[data-rtick=\"{id}\"]"), false);
}

fn finish(s: &mut Session, extra: &str) {
    let Some((ai, r)) = cur_rec(s) else { return };
    let a = &mut s.book.accounts[ai];
    let mut n = 0;
    for t in a.txns.iter_mut().filter(|t| t.clr == "c") {
        t.clr = "R".into();
        n += 1;
    }
    a.extra.insert("lastRec".into(), serde_json::to_value(LastRec { date: r.date.clone(), bal: r.bal }).unwrap());
    a.extra.remove("recon");
    let acct = a.id.clone();
    s.ui.view = View::Account;
    s.ui.sel = None;
    let msg = format!("Reconciled to the {} statement. {n} transaction{} marked R.{extra}", day_name(&r.date, &s.today),
        if n == 1 { "" } else { "s" });
    s.say(&msg, true);
    s.ui.stamp = Some(Stamp { acct, msg, land: true });
}

fn finish_later(s: &mut Session) {
    let Some((_, r)) = cur_rec(s) else { return };
    s.ui.form = None;
    s.ui.view = View::Account;
    s.ui.sel = None;
    s.say_plain(&format!("Your cleared marks are kept. Click Reconcile… to carry on with the {} statement.", day_name(&r.date, &s.today)));
}

fn try_finish(s: &mut Session) {
    let Some((ai, r)) = cur_rec(s) else { return };
    let diff = figures(&s.book.accounts[ai], &r).diff;
    if diff != 0 {
        return open_form(s, RecForm::NotBalanced { diff });
    }
    s.push_undo(&format!("reconciling to the {} statement", day_name(&r.date, &s.today)));
    finish(s, "");
}

fn adjust(s: &mut Session) {
    let Some((ai, r)) = cur_rec(s) else { return };
    let a = &s.book.accounts[ai];
    let diff = figures(a, &r).diff;
    let amt = sign(a) * diff;
    s.push_undo(&format!("reconciling to the {} statement", day_name(&r.date, &s.today)));
    let id = s.book.next_id();
    let a = &mut s.book.accounts[ai];
    a.txns.push(Txn { id, date: r.date.clone(), num: String::new(), payee: "Reconcile adjustment".into(), cat: String::new(), amt,
        clr: "c".into(), hand: false, link: None, memo: String::new(), split: None, unrev: None, dl: None, bank: None, fitid: None,
        extra: Default::default() });
    a.sort_txns();
    s.ui.form = None;
    finish(s, &format!(" An adjustment of {} was added.", m(diff.abs())));
}

/// The Reconcile screen's actions. True when it took the intent.
pub fn handle(s: &mut Session, i: &Intent) -> bool {
    if s.ui.view != View::Reconcile {
        return false;
    }
    match i {
        Intent::RecTick { id } => toggle(s, *id),
        Intent::RecFocus { id } => s.focus(&format!("[data-rtick=\"{id}\"]"), false),
        Intent::RecFinish => try_finish(s),
        Intent::RecLater => finish_later(s),
        Intent::RecAdd => open_form(s, RecForm::Txn(None)),
        Intent::RecEdit { id } => open_form(s, RecForm::Txn(Some(*id))),
        Intent::RecStatement => open_form(s, RecForm::Statement),
        _ => return false,
    }
    true
}

/// The reconcile forms' own buttons. True when it took the intent.
pub fn handle_form(s: &mut Session, i: &Intent) -> bool {
    let Some(Form { kind: FormKind::Rec(RecForm::NotBalanced { .. }), .. }) = &s.ui.form else { return false };
    match i {
        Intent::RecLater => finish_later(s),
        Intent::RecAdjust => adjust(s),
        _ => return false,
    }
    true
}

pub fn submit(s: &mut Session, f: Form) {
    let FormKind::Rec(k) = &f.kind else { return };
    let Some(ai) = s.cur_index() else { return };
    let back = |s: &mut Session, f: Form, msg: &str, field: &str| {
        s.ui.form = Some(f);
        forms::fail(s, msg, field);
    };
    match k {
        RecForm::NotBalanced { .. } => s.focus(".rtick:not(:checked)", false),
        RecForm::Statement => {
            let a = &s.book.accounts[ai];
            let w = words(a);
            let sg = sign(a);
            let r = recon(a);
            let Some(date) = parse_date(f.val("date"), &s.today) else {
                return back(s, f, "Type the statement ending date as month/day/year, for example 12/8/2026.", "date");
            };
            let bal = match parse_amount(f.val("bal")) {
                Some(b) if !f.val("bal").trim().is_empty() => b,
                _ => return back(s, f, "Type the ending balance from the statement, for example 1,151.85.", "bal"),
            };
            let mut extras = vec![];
            for (k, label, payee, cat, xs) in w.extras {
                match parse_amount(f.val(k)) {
                    Some(v) if v >= 0 => {
                        if v > 0 {
                            extras.push((k, payee, cat, xs * v));
                        }
                    }
                    _ => return back(s, f, &format!("Type {} as an amount, for example 14.32, or leave it blank.", label.to_lowercase()), k),
                }
            }
            s.push_undo(&match &r {
                Some(_) => "the change to the statement".into(),
                None => format!("starting the {} reconcile", day_name(&date, &s.today)),
            });
            if let Some(r) = &r {
                let ids: Vec<i64> = r.added.values().copied().collect();
                s.book.accounts[ai].txns.retain(|t| !ids.contains(&t.id) || t.clr == "R");
            }
            let mut added = BTreeMap::new();
            for (k, payee, cat, amt) in extras {
                let id = s.book.next_id();
                s.book.accounts[ai].txns.push(Txn { id, date: date.clone(), num: String::new(), payee: payee.into(), cat: cat.into(),
                    amt, clr: "c".into(), hand: false, link: None, memo: String::new(), split: None, unrev: None, dl: None,
                    bank: None, fitid: None, extra: Default::default() });
                added.insert(k.to_string(), id);
            }
            let a = &mut s.book.accounts[ai];
            a.sort_txns();
            a.extra.insert("recon".into(), serde_json::to_value(Recon { date, bal: sg * bal, added }).unwrap());
            s.ui.view = View::Reconcile;
            s.ui.msg = None;
            s.focus(".rtick", false);
        }
        RecForm::Txn(id) => {
            let id = *id;
            let a = &s.book.accounts[ai];
            let base = id.and_then(|id| a.txn(id)).cloned();
            let split = base.as_ref().and_then(|t| t.split.as_ref()).is_some();
            let Some(date) = parse_date(f.val("date"), &s.today) else {
                return back(s, f, "Type the date as month/day/year, for example 12/8/2026.", "date");
            };
            let payee = f.val("payee").trim().to_string();
            if payee.is_empty() {
                return back(s, f, "Type who the payee is.", "payee");
            }
            let mag = if split { base.as_ref().map(|t| t.amt.abs()) } else { parse_amount(f.val("amt")) };
            let Some(mag) = mag.filter(|&v| v > 0) else {
                return back(s, f, "Type the amount, for example 15.49.", "amt");
            };
            let cat = if split { String::new() } else { f.val("cat").trim().to_string() };
            if let Some(to) = xfer_target(&cat).filter(|_| is_xfer(&cat)) {
                if s.book.acct_by_name(to).is_none_or(|x| x.id == a.id) {
                    let msg = format!("There is no other account called “{to}”. Choose one from the list.");
                    return back(s, f, &msg, "cat");
                }
            }
            s.push_undo(&format!("{} “{payee}”", if id.is_none() { "adding" } else { "the change to" }));
            let amt = if f.val("kind") == "in" { mag } else { -mag };
            let tid = match id {
                Some(id) => id,
                None => {
                    let id = s.book.next_id();
                    s.book.accounts[ai].txns.push(Txn { id, date: String::new(), num: String::new(), payee: String::new(),
                        cat: String::new(), amt: 0, clr: "c".into(), hand: true, link: None, memo: String::new(), split: None,
                        unrev: None, dl: None, bank: None, fitid: None, extra: Default::default() });
                    id
                }
            };
            if let Some(t) = s.book.accounts[ai].txns.iter_mut().find(|t| t.id == tid) {
                t.date = date;
                t.payee = payee.clone();
                if !split {
                    t.cat = cat;
                }
                t.amt = amt;
            }
            s.book.sync_transfer(ai, tid);
            s.book.accounts[ai].sort_txns();
            s.say(&format!("{} “{payee}”, {}.", if id.is_none() { "Added and cleared" } else { "Saved" }, m(mag)), true);
            s.focus(&format!("[data-rtick=\"{tid}\"]"), false);
        }
    }
}

/// Undo can take away the reconcile the screen shows: then the register shows instead.
pub fn check_view(s: &mut Session) {
    if s.ui.view == View::Reconcile && cur_rec(s).is_none() {
        s.ui.view = View::Account;
    }
}

/* ---------- views ---------- */

fn on(i: &Intent) -> String {
    forms::on(i)
}

fn icon(id: &str) -> String {
    format!("<svg class=\"icon\" aria-hidden=\"true\"><use href=\"#i-{id}\"/></svg>")
}

/// The stamp for the register's heading, or "".
pub fn stamp(s: &Session, a: &Account) -> String {
    let (Some(st), Some(l), Some(msg)) = (&s.ui.stamp, last_rec(a), &s.ui.msg) else { return String::new() };
    if st.acct != a.id || st.msg != msg.text {
        return String::new();
    }
    let d = day_name(&l.date, &s.today);
    format!("<span class=\"stamp head-stamp{}\" role=\"img\" aria-label=\"Reconciled {d}\">Reconciled {d}</span>",
        if st.land { " land" } else { "" })
}

/// For the screen reader: the difference after each change.
pub fn live(s: &Session) -> String {
    if s.ui.view != View::Reconcile {
        return String::new();
    }
    let Some((ai, r)) = cur_rec(s) else { return String::new() };
    match figures(&s.book.accounts[ai], &r).diff {
        0 => "Balanced".into(),
        d => format!("Difference {}", m(d.abs())),
    }
}

fn hint(a: &Account, r: &Recon, f: &Figures) -> String {
    let s = sign(a);
    let x = m(f.diff.abs());
    let misses: Vec<&&Txn> = f.open.iter().filter(|t| t.clr != "c" && s * t.amt == f.diff).collect();
    if let Some(t) = misses.iter().find(|t| t.date <= r.date).or(misses.first()) {
        return format!("“{}” on {} is exactly {x}. Is it on the statement?", esc(&t.payee), day_name(&t.date, &r.date));
    }
    if let Some(t) = f.open.iter().find(|t| t.clr == "c" && s * t.amt == -f.diff) {
        return format!("You marked “{}” on {} as cleared, and it is exactly {x}. Is it really on the statement?",
            esc(&t.payee), day_name(&t.date, &r.date));
    }
    "Check each amount against the statement. If something on the statement is not in this list, use Add Missing Transaction…".into()
}

pub fn sheet(s: &Session, a: &Account, msg: &str) -> String {
    let Some(r) = recon(a) else { return String::new() };
    let w = words(a);
    let f = figures(a, &r);
    let sg = sign(a);
    let in_period: Vec<&Txn> = f.open.iter().copied().filter(|t| t.date <= r.date).collect();
    let after: Vec<&Txn> = f.open.iter().copied().filter(|t| t.date > r.date).collect();
    let groups: [(&str, Vec<&Txn>, &str); 3] = [
        (w.minus, in_period.iter().copied().filter(|t| sg * t.amt < 0).collect(), ""),
        (w.plus, in_period.iter().copied().filter(|t| sg * t.amt > 0).collect(), ""),
        ("After the statement date", after, "These are dated after the statement. Mark one cleared only if it is on this statement."),
    ];
    let order: Vec<i64> = groups.iter().flat_map(|g| g.1.iter().map(|t| t.id)).collect();
    let row = |t: &Txn| {
        let at = order.iter().position(|&x| x == t.id).unwrap();
        let mut keys = serde_json::Map::new();
        if at > 0 {
            keys.insert("ArrowUp".into(), serde_json::to_value(Intent::RecFocus { id: order[at - 1] }).unwrap());
        }
        if let Some(&next) = order.get(at + 1) {
            keys.insert("ArrowDown".into(), serde_json::to_value(Intent::RecFocus { id: next }).unwrap());
        }
        let on_ = t.clr == "c";
        let cat = t.cat_text();
        format!(r#"<tr data-rtx="{id}" class="{cls}"{tick} data-keys="{keys}">
      <td class="col-clr"><input type="checkbox" class="rtick" data-rtick="{id}"{checked}
        aria-label="{payee}, {day}, {amt}"></td>
      <td>{day}</td>
      <td class="who"><div class="clip">{payee}</div><div class="what clip">{cat}</div></td>
      <td class="num amt">{amt}</td>
      <td class="acts"><button class="btn sm quiet" data-redit{edit} aria-label="Edit {payee}">Edit…</button></td></tr>"#,
            id = t.id, cls = if on_ { "on" } else { "" }, tick = on(&Intent::RecTick { id: t.id }),
            keys = esc(&Value::Object(keys).to_string()), checked = if on_ { " checked" } else { "" },
            payee = esc(&t.payee), day = day_name(&t.date, &s.today), amt = m(t.amt.abs()),
            cat = esc(if cat.is_empty() { "No category" } else { &cat }), edit = on(&Intent::RecEdit { id: t.id }))
    };
    let body: String = groups.iter().filter(|g| !g.1.is_empty()).map(|(title, xs, note)| {
        format!("<tr class=\"sect\"><td colspan=\"5\"><h2 class=\"label\">{title} <span class=\"count\">{} of {} cleared</span></h2>{}</td></tr>{}",
            xs.iter().filter(|t| t.clr == "c").count(), xs.len(),
            if note.is_empty() { String::new() } else { format!("<p class=\"sect-note\">{note}</p>") },
            xs.iter().map(|t| row(t)).collect::<String>())
    }).collect();
    let body = if body.is_empty() {
        "<tr class=\"empty\"><td colspan=\"5\">Nothing left to clear. Everything in this account is already reconciled.</td></tr>".into()
    } else { body };
    let x = m(f.diff.abs());
    let why = match f.diff {
        0 => format!("{} Balanced. Click Finish Now.", icon("check")),
        d if d > 0 => format!("The statement is {x} more than your cleared transactions."),
        _ => format!("Your cleared transactions are {x} more than the statement."),
    };
    let hint_p = if f.diff == 0 { String::new() } else { format!("<p class=\"recon-hint\">{}<span>{}</span></p>", icon("search"), hint(a, &r, &f)) };
    format!(r#"<header class="sheet-head recon-head">
      <div><h1>Reconcile {name}</h1>
        <div class="sub">Statement of {day} · <button class="linkbtn" data-rstmt{stmt_i}>Edit statement…</button></div></div>
      <div class="diff{ok}">
        <span class="label">Difference</span>
        <b class="num">{diff}</b>
        <span class="why">{why}</span>
      </div>
    </header>
    <dl class="recon-math" aria-label="How the difference is worked out">
      <div><dt>{prev_l}</dt><dd class="num">{prev}</dd></div>
      <div><dt>+ {plus} cleared ({na})</dt><dd class="num">{sa}</dd></div>
      <div><dt>− {minus} cleared ({ns})</dt><dd class="num">{ss}</dd></div>
      <div class="eq"><dt>= Cleared balance</dt><dd class="num">{tb}</dd></div>
      <div class="stmt"><dt>Statement ending balance</dt><dd class="num">{stmt}</dd></div>
    </dl>
    {hint_p}
    <div class="table-wrap">
      <table class="register bills recon" aria-label="Transactions to mark cleared against the statement">
        <colgroup><col style="width:64px"><col style="width:136px"><col><col style="width:140px"><col style="width:110px"></colgroup>
        <thead><tr><th class="col-clr" scope="col"><abbr title="Cleared">Clr</abbr></th><th scope="col">Date</th><th scope="col">Payee</th>
          <th scope="col" class="num">Amount</th><th scope="col"><span class="sr">Actions</span></th></tr></thead>
        <tbody>{body}</tbody>
      </table>
    </div>
    <footer class="toolbar" aria-label="Reconcile actions">
      <button class="btn primary" data-rfinish{finish_i}>{check} Finish Now</button>
      <button class="btn" data-rlater{later_i}>Save and Finish Later</button>
      <button class="btn" data-radd{add_i}>{plus_i} Add Missing Transaction…</button>
      <span class="msg" id="msg" role="status" aria-live="polite">{msg}</span>
    </footer>"#,
        name = esc(&a.name), day = day_name(&r.date, &s.today), stmt_i = on(&Intent::RecStatement),
        ok = if f.diff == 0 { " ok" } else { "" }, diff = if f.diff == 0 { "0.00".into() } else { x },
        prev_l = if last_rec(a).is_some() { "Last statement" } else { "Starting balance" }, prev = m(f.prev),
        plus = w.plus, minus = w.minus, na = f.adds.0, sa = m(f.adds.1), ns = f.subs.0, ss = m(f.subs.1),
        tb = m(f.ticked_bal), stmt = m(f.stmt), finish_i = on(&Intent::RecFinish), later_i = on(&Intent::RecLater),
        add_i = on(&Intent::RecAdd), check = icon("check"), plus_i = icon("plus"))
}

/// (header, body, footer) of a reconcile form.
pub fn render(s: &Session, f: &Form, k: &RecForm) -> (String, String, String) {
    let Some(a) = s.cur() else { return Default::default() };
    let w = words(a);
    let cancel = format!("<button type=\"button\" class=\"btn\" data-form-cancel{}>Cancel</button>", on(&Intent::FormCancel));
    let ok = |words: &str| format!("<button type=\"submit\" class=\"btn primary\"{}>{words}</button>", on(&Intent::FormSubmit));
    let field = |name: &str, extra: &str| format!("<input class=\"field short{}\" id=\"f-{name}\" name=\"form.{name}\" value=\"{}\" {extra} autocomplete=\"off\">",
        if name == "date" { "" } else { " num" }, esc(f.val(name)));
    let date_keys = format!("data-datekeys=\"{}\"", crate::views::DATE_KEYS);
    match k {
        RecForm::Statement => {
            let r = recon(a);
            let prev = m(sign(a) * reconciled_bal(a));
            let note = match last_rec(a) {
                Some(l) => format!("Last statement ({}): {prev}. This statement’s previous balance should say the same.", day_name(&l.date, &s.today)),
                None => format!("Starting balance: {prev}."),
            };
            let extras: String = w.extras.iter().map(|(k, label, ..)| format!("<label for=\"f-{k}\">{label}</label>{}",
                field(k, "placeholder=\"None\" inputmode=\"decimal\""))).collect();
            (format!("<h2 id=\"form-title\">{}: {}</h2><p>Have the statement in front of you. Type its date and balance.</p>",
                if r.is_some() { "Edit Statement" } else { "Reconcile" }, esc(&a.name)),
             format!("<div class=\"form-grid\"><label for=\"f-date\">Statement Ending Date</label>{}\
                <label for=\"f-bal\">Statement Ending Balance</label><div>{}<p class=\"form-note\">{note}</p></div>{extras}</div>\
                <p class=\"form-note pad\">Interest and fees go into the register on the statement date, already marked cleared.</p>",
                field("date", &date_keys), field("bal", "inputmode=\"decimal\"")),
             format!("<span class=\"end\"></span>{cancel}{}", ok(if r.is_some() { "Save Statement" } else { "Start Reconciling" })))
        }
        RecForm::NotBalanced { diff } => {
            let x = m(diff.abs());
            ("<h2 id=\"form-title\">Not balanced yet</h2>".to_string() + &format!("<p>The sum of your cleared transactions does not match your ending balance: it is {x} away. Usually that is a missed tick, a missing transaction, or an amount typed differently.</p>"),
             format!("<p class=\"form-note pad\">An adjustment adds a transaction called “Reconcile adjustment” for {x} so the two match. Use it only if you can’t find the difference.</p>"),
             format!("<button type=\"button\" class=\"btn\" data-radjust{}>Add Adjustment</button><span class=\"end\"></span>\
                <button type=\"button\" class=\"btn\" data-rlater{}>Save and Finish Later</button>{}",
                on(&Intent::RecAdjust), on(&Intent::RecLater), ok("Keep looking")))
        }
        RecForm::Txn(id) => {
            let t = id.and_then(|id| a.txn(id));
            let split = t.and_then(|t| t.split.as_ref()).map(Vec::len);
            let kind = f.val("kind");
            let radio = |v: &str, text: &str| format!("<label class=\"seg-opt\"><input type=\"radio\" name=\"form.kind\" value=\"{v}\"{}><span>{text}</span></label>",
                if kind == v { " checked" } else { "" });
            let cat = match split {
                Some(n) => format!("<span class=\"form-static\">Split ({n})</span>"),
                None => format!("<input class=\"field\" id=\"f-cat\" name=\"form.cat\" value=\"{}\" list=\"cat-list\" autocomplete=\"off\">", esc(f.val("cat"))),
            };
            let amt = match split {
                Some(n) => format!("{}<p class=\"form-note\">Split into {n} lines. Change the lines in the register.</p>", field("amt", "inputmode=\"decimal\" readonly")),
                None => field("amt", "inputmode=\"decimal\""),
            };
            (match t {
                None => "<h2 id=\"form-title\">Add Missing Transaction</h2><p>Something on the statement that isn’t in your register. It is added already marked cleared.</p>".into(),
                Some(t) => format!("<h2 id=\"form-title\">Edit: {}</h2><p>Change it to match the statement.</p>", esc(&t.payee)),
            },
             format!("<div class=\"form-grid\"><span class=\"lbl\" id=\"kind-l\">This is</span>\
                <div class=\"seg-radio\" role=\"radiogroup\" aria-labelledby=\"kind-l\">{}{}</div>\
                <label for=\"f-date\">Date</label>{}\
                <label for=\"f-payee\">Payee</label><input class=\"field\" id=\"f-payee\" name=\"form.payee\" value=\"{}\" list=\"payee-list\" autocomplete=\"off\">\
                <label for=\"f-cat\">Category</label>{cat}<label for=\"f-amt\">Amount</label><div>{amt}</div></div>",
                radio("out", w.out_kind), radio("in", w.in_kind), field("date", &date_keys), esc(f.val("payee"))),
             format!("<span class=\"end\"></span>{cancel}{}", ok(if t.is_none() { "Add as Cleared" } else { "Save" })))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controller::tests::{go, sample, with};

    fn diff(s: &Session) -> i64 {
        let (ai, r) = cur_rec(s).unwrap();
        figures(&s.book.accounts[ai], &r).diff
    }

    #[test]
    fn visa_statement_balances_after_netflix() {
        let mut s = sample();
        go(&mut s, Intent::OpenAccount { id: "visa".into() });
        go(&mut s, Intent::Menu { id: "reconcile".into() });
        assert_eq!(s.ui.form.as_ref().unwrap().val("date"), "12/8/2026");
        with(&mut s, Intent::FormSubmit, &[("form.date", "12/8/2026"), ("form.bal", "1,151.85"), ("form.int", "14.32"), ("form.fee", "")]);
        assert_eq!(s.ui.view, View::Reconcile);
        assert_eq!(diff(&s), 1549);
        let netflix = s.cur().unwrap().txns.iter().find(|t| t.payee == "Netflix" && t.clr.is_empty() && t.date <= "2026-12-08".into()).unwrap().id;
        go(&mut s, Intent::RecTick { id: netflix });
        assert_eq!(diff(&s), 0);
        go(&mut s, Intent::RecFinish);
        assert_eq!(s.ui.view, View::Account);
        assert!(s.ui.msg.as_ref().unwrap().text.starts_with("Reconciled to the Dec 8 statement. 7 transactions marked R."));
        go(&mut s, Intent::Undo);
        assert!(recon(s.cur().unwrap()).is_some());
    }

    #[test]
    fn adjustment_closes_the_gap() {
        let mut s = sample();
        go(&mut s, Intent::OpenAccount { id: "citi".into() });
        go(&mut s, Intent::Menu { id: "reconcile".into() });
        with(&mut s, Intent::FormSubmit, &[("form.bal", "312.40")]);
        let d = diff(&s);
        assert_ne!(d, 0);
        go(&mut s, Intent::RecFinish);
        go(&mut s, Intent::RecAdjust);
        assert!(s.ui.msg.as_ref().unwrap().text.ends_with(&format!("An adjustment of {} was added.", m(d.abs()))));
        assert!(s.cur().unwrap().txns.iter().any(|t| t.payee == "Reconcile adjustment" && t.clr == "R"));
    }

    fn html(r: &crate::controller::Reply) -> String {
        r.regions.iter().map(|(_, h)| h.as_str()).collect()
    }

    fn start_citi(s: &mut Session, bal: &str) {
        go(s, Intent::OpenAccount { id: "citi".into() });
        go(s, Intent::Menu { id: "reconcile".into() });
        with(s, Intent::FormSubmit, &[("form.bal", bal)]);
        assert_eq!(s.ui.view, View::Reconcile);
    }

    #[test]
    fn a_closed_account_or_no_register_is_not_reconciled() {
        let mut s = sample();
        go(&mut s, Intent::RepOpen { id: "cat".into() });
        assert_eq!(s.ui.view, View::Reports);
        go(&mut s, Intent::Menu { id: "reconcile".into() });
        assert!(s.ui.form.is_none());
        assert_eq!(s.ui.msg.as_ref().unwrap().text, "Open an account’s register first: click it on the left.");
        go(&mut s, Intent::OpenAccount { id: "cu".into() });
        go(&mut s, Intent::Menu { id: "reconcile".into() });
        assert!(s.ui.form.is_none());
        assert!(s.ui.msg.as_ref().unwrap().text.starts_with("This account is closed."));
    }

    #[test]
    fn the_statement_step_refuses_what_it_cant_read_and_keeps_what_was_typed() {
        let mut s = sample();
        go(&mut s, Intent::OpenAccount { id: "citi".into() });
        go(&mut s, Intent::Menu { id: "reconcile".into() });
        let cases = [
            (vec![("form.date", "13/45/2026"), ("form.bal", "10.00")], "Type the statement ending date", "date"),
            (vec![("form.date", "12/8/2026"), ("form.bal", "")], "Type the ending balance", "bal"),
            (vec![("form.bal", "10.00"), ("form.int", "-3")], "Type interest charged as an amount", "int"),
            (vec![("form.int", ""), ("form.fee", "lots")], "Type fees charged as an amount", "fee"),
        ];
        for (fields, msg, field) in cases {
            let r = with(&mut s, Intent::FormSubmit, &fields);
            let f = s.ui.form.as_ref().expect("the form stays open");
            assert!(f.err.starts_with(msg), "{}", f.err);
            assert_eq!(r.invalid, Some(format!("form.{field}")));
            assert_eq!(s.ui.view, View::Account);
        }
    }

    #[test]
    fn editing_the_statement_replaces_the_interest_it_added() {
        let mut s = sample();
        go(&mut s, Intent::OpenAccount { id: "citi".into() });
        go(&mut s, Intent::Menu { id: "reconcile".into() });
        with(&mut s, Intent::FormSubmit, &[("form.bal", "300.00"), ("form.int", "4.10"), ("form.fee", "35")]);
        let n = s.cur().unwrap().txns.len();
        go(&mut s, Intent::RecStatement);
        let f = s.ui.form.as_ref().unwrap();
        assert_eq!((f.val("bal"), f.val("int"), f.val("fee")), ("300.00", "4.10", "35.00"));
        with(&mut s, Intent::FormSubmit, &[("form.bal", "300.00"), ("form.int", "5.00"), ("form.fee", "")]);
        let a = s.cur().unwrap();
        assert_eq!(a.txns.len(), n - 1);
        assert!(a.txns.iter().any(|t| t.payee == "Interest charge" && t.amt == -500 && t.clr == "c"));
        assert!(!a.txns.iter().any(|t| t.payee == "Card fee"));
        go(&mut s, Intent::Undo);
        assert!(s.cur().unwrap().txns.iter().any(|t| t.payee == "Card fee"));
    }

    #[test]
    fn a_missing_transaction_is_added_cleared_or_refused_in_plain_words() {
        let mut s = sample();
        start_citi(&mut s, "312.40");
        go(&mut s, Intent::RecAdd);
        let cases = [
            (vec![("form.date", "02/30/2026")], "Type the date", "date"),
            (vec![("form.date", "12/8/2026"), ("form.payee", " ")], "Type who the payee is.", "payee"),
            (vec![("form.payee", "Costco"), ("form.amt", "0")], "Type the amount", "amt"),
            (vec![("form.payee", "Costco"), ("form.amt", "5"), ("form.cat", "Transfer: Nowhere Bank")], "There is no other account called “Nowhere Bank”.", "cat"),
            (vec![("form.payee", "Costco"), ("form.amt", "5"), ("form.cat", "Transfer: Costco Citi Visa")], "There is no other account called “Costco Citi Visa”.", "cat"),
        ];
        for (fields, msg, field) in cases {
            let r = with(&mut s, Intent::FormSubmit, &fields);
            let f = s.ui.form.as_ref().expect("the form stays open");
            assert!(f.err.starts_with(msg), "{}", f.err);
            assert_eq!(r.invalid, Some(format!("form.{field}")));
        }
        let before = diff(&s);
        with(&mut s, Intent::FormSubmit, &[("form.kind", "out"), ("form.payee", "Costco"), ("form.amt", "12.34"), ("form.cat", "Groceries")]);
        assert_eq!(s.ui.msg.as_ref().unwrap().text, "Added and cleared “Costco”, 12.34.");
        let t = s.cur().unwrap().txns.iter().find(|t| t.payee == "Costco" && t.amt == -1234).unwrap();
        assert_eq!((t.amt, t.clr.as_str(), t.cat.as_str()), (-1234, "c", "Groceries"));
        assert_eq!(diff(&s), before - 1234);
    }

    #[test]
    fn edit_shows_the_transaction_and_saves_the_change() {
        let mut s = sample();
        start_citi(&mut s, "312.40");
        let t = s.cur().unwrap().txns.iter().find(|t| t.clr != "R").unwrap().clone();
        let r = go(&mut s, Intent::RecEdit { id: t.id });
        let f = s.ui.form.as_ref().unwrap();
        assert_eq!((f.val("payee"), f.val("cat"), f.val("amt")), (t.payee.as_str(), t.cat.as_str(), m(t.amt.abs()).as_str()));
        assert!(html(&r).contains(&format!("Edit: {}", esc(&t.payee))));
        with(&mut s, Intent::FormSubmit, &[("form.kind", "in"), ("form.payee", "Refund"), ("form.amt", "1.00"), ("form.cat", "")]);
        assert_eq!(s.ui.msg.as_ref().unwrap().text, "Saved “Refund”, 1.00.");
        let u = s.cur().unwrap().txn(t.id).unwrap();
        assert_eq!((u.payee.as_str(), u.amt), ("Refund", 100));
    }

    #[test]
    fn a_split_is_edited_here_only_by_date_and_payee() {
        let mut s = sample();
        go(&mut s, Intent::OpenAccount { id: "chk".into() });
        go(&mut s, Intent::Menu { id: "reconcile".into() });
        with(&mut s, Intent::FormSubmit, &[("form.bal", "1000.00")]);
        let t = s.cur().unwrap().txns.iter().find(|t| t.clr != "R" && t.split.is_some()).unwrap().clone();
        let r = go(&mut s, Intent::RecEdit { id: t.id });
        let h = html(&r);
        let n = t.split.as_ref().unwrap().len();
        assert!(h.contains(&format!("Split ({n})")) && h.contains(&format!("Split into {n} lines.")), "{h}");
        with(&mut s, Intent::FormSubmit, &[("form.kind", "out"), ("form.payee", "Mortgage"), ("form.amt", "1.00"), ("form.cat", "Groceries")]);
        let u = s.cur().unwrap().txn(t.id).unwrap();
        assert_eq!((u.payee.as_str(), u.amt, u.cat.as_str(), u.split.as_ref().map(Vec::len)), ("Mortgage", t.amt, "", Some(n)));
    }

    #[test]
    fn a_reconciled_transaction_cant_be_unticked() {
        let mut s = sample();
        go(&mut s, Intent::OpenAccount { id: "visa".into() });
        go(&mut s, Intent::Menu { id: "reconcile".into() });
        with(&mut s, Intent::FormSubmit, &[("form.bal", "1,151.85")]);
        let r = s.cur().unwrap().txns.iter().find(|t| t.clr == "R").unwrap().id;
        let undo = s.undo_label().map(str::to_string);
        go(&mut s, Intent::RecTick { id: r });
        assert_eq!(s.cur().unwrap().txn(r).unwrap().clr, "R");
        assert_eq!(s.undo_label().map(str::to_string), undo);
    }

    #[test]
    fn not_balanced_can_wait_and_undo_of_the_start_goes_back_to_the_register() {
        let mut s = sample();
        start_citi(&mut s, "999.99");
        go(&mut s, Intent::RecFinish);
        assert!(matches!(s.ui.form.as_ref().unwrap().kind, FormKind::Rec(RecForm::NotBalanced { .. })));
        go(&mut s, Intent::RecLater);
        assert_eq!(s.ui.view, View::Account);
        assert!(s.ui.msg.as_ref().unwrap().text.starts_with("Your cleared marks are kept."));
        go(&mut s, Intent::Menu { id: "reconcile".into() });
        assert_eq!(s.ui.view, View::Reconcile);
        assert!(s.ui.msg.as_ref().unwrap().text.starts_with("Carrying on with the reconcile you started."));
        go(&mut s, Intent::Undo);
        assert_eq!(s.ui.view, View::Account);
        assert!(recon(s.cur().unwrap()).is_none());
    }

    #[test]
    fn the_hint_names_a_transaction_that_is_exactly_the_difference_or_asks_to_check_each() {
        let mut s = sample();
        start_citi(&mut s, "312.40");
        let a = s.cur().unwrap();
        let r = recon(a).unwrap();
        let open: Vec<Txn> = a.txns.iter().filter(|t| t.clr != "R").cloned().collect();
        let f = figures(a, &r);
        let h = hint(a, &r, &f);
        let exact = open.iter().any(|t| sign(a) * t.amt == f.diff || sign(a) * t.amt == -f.diff);
        assert_eq!(h.starts_with("Check each amount"), !exact, "{h}");
        with(&mut s, Intent::RecStatement, &[]);
        with(&mut s, Intent::FormSubmit, &[("form.bal", "0.01")]);
        let a = s.cur().unwrap();
        let r = recon(a).unwrap();
        assert!(hint(a, &r, &figures(a, &r)).starts_with("Check each amount against the statement."));
    }

    #[test]
    fn with_everything_reconciled_the_list_says_so() {
        let mut s = sample();
        let ai = s.book.accounts.iter().position(|a| a.id == "citi").unwrap();
        for t in &mut s.book.accounts[ai].txns {
            t.clr = "R".into();
        }
        go(&mut s, Intent::OpenAccount { id: "citi".into() });
        go(&mut s, Intent::Menu { id: "reconcile".into() });
        let r = with(&mut s, Intent::FormSubmit, &[("form.bal", "0")]);
        assert!(html(&r).contains("Nothing left to clear."));
    }
}
