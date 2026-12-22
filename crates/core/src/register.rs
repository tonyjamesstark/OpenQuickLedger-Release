//! The register's actions: selecting, editing and saving transactions, splits, cleared marks, filters, undo.

use serde_json::Map;

use crate::controller::{Col, Draft, Edit, Intent, Request, Session, SplitDlg, SplitLine, View};
use crate::format::{date_key, m, mdy, parse_amount, parse_date};
use crate::list;
use crate::model::{is_xfer, Clr, Filters, Line, Txn};

/// Handles the register's intents; false when `i` isn't one of them.
pub fn handle(s: &mut Session, i: &Intent, req: &Request) -> bool {
    match i {
        Intent::Open { view } => {
            s.show(*view);
        }
        Intent::OpenAccount { id } => {
            s.open_account(Some(id));
        }
        Intent::ToggleHidden => s.ui.show_hidden = !s.ui.show_hidden,
        Intent::ToggleDetails => toggle_details(s),
        Intent::GoTo { id } => crate::all::open_in_register(s, *id),
        Intent::Edit { id } => start_edit(s, *id),
        Intent::SaveEdit => save_edit(s),
        Intent::CancelEdit => cancel_edit(s),
        Intent::PayeeChosen => autofill(s),
        Intent::DateKey { key, field } => {
            let cur = req.fields.get(field).and_then(|v| parse_date(v, &s.today)).unwrap_or_else(|| s.today.clone());
            if let Some(d) = date_key(key, &cur, &s.today) {
                s.reply().values.insert(field.clone(), mdy(&d));
            }
        }
        Intent::ToggleCleared { id } => {
            if !s.blocked_by_edit() {
                toggle_cleared(s, *id);
            }
        }
        Intent::Unreconcile { id } => {
            if !s.blocked_by_edit() {
                unreconcile(s, *id);
            }
        }
        Intent::Delete => {
            if !s.blocked_by_edit() {
                delete_selected(s);
            }
        }
        Intent::Duplicate => {
            if !s.blocked_by_edit() {
                duplicate_selected(s);
            }
        }
        Intent::Undo => {
            if s.ui.split.is_none() {
                s.step(true)
            }
        }
        Intent::Redo => {
            if s.ui.split.is_none() {
                s.step(false)
            }
        }
        Intent::Reopen => {
            if let Some(ai) = s.cur_index() {
                let name = s.book.accounts[ai].name.clone();
                s.push_undo(&format!("reopening {name}"));
                s.book.accounts[ai].closed = false;
                s.say(&format!("{name} is open again."), true);
            }
        }
        Intent::OpenSplit { id } => {
            if let Some(id) = id {
                start_edit(s, Some(*id));
            }
            if s.ui.edit.is_some() {
                open_split(s);
            }
        }
        Intent::SplitChanged => {}
        Intent::SplitAddLine => add_split_line(s),
        Intent::SplitRemoveLine { n } => {
            if let Some(d) = &mut s.ui.split {
                if d.lines.len() > 1 && *n < d.lines.len() {
                    d.lines.remove(*n);
                }
            }
        }
        Intent::SplitAdjust => {
            if let Some(d) = &mut s.ui.split {
                let (sum, bad) = split_sum(d);
                if !bad {
                    d.total = sum;
                }
                s.focus("[data-split-done]", false);
            }
        }
        Intent::SplitDone => close_split(s, true),
        Intent::SplitCancel => close_split(s, false),
        Intent::Review { id } => {
            if !s.blocked_by_edit() {
                mark_reviewed(s, *id);
            }
        }
        Intent::ShowUnreviewed => {
            if !s.blocked_by_edit() {
                show_downloads(s, "unrev");
            }
        }
        _ => return false,
    }
    true
}

/// The running balance only reads true in date order.
pub fn by_date(s: &Session) -> bool {
    s.ui.reg.sort.col == Col::Date
}

fn draft_from(t: &Txn) -> Draft {
    Draft {
        date: mdy(&t.date),
        num: t.num.clone(),
        payee: t.payee.clone(),
        cat: t.cat.clone(),
        split: t.split.clone(),
        out: if t.amt < 0 { m(-t.amt) } else { String::new() },
        inn: if t.amt > 0 { m(t.amt) } else { String::new() },
        clr: t.clr,
        memo: t.memo.clone(),
    }
}

pub fn start_edit(s: &mut Session, id: Option<i64>) {
    let Some(ai) = id.map_or_else(|| s.cur_index(), |id| list::account_of(s, id)) else { return };
    if s.book.accounts[ai].closed {
        return s.say_plain(&list::closed_note(s, &s.book.accounts[ai]));
    }
    if s.blocked_by_edit() {
        return;
    }
    if let Some(note) = id.and_then(|id| s.book.accounts[ai].txn(id)).and_then(|t| split_leg(s, t)) {
        s.list_mut().sel = id;
        return s.say_plain(&format!("{note} Change it there."));
    }
    let a = &s.book.accounts[ai];
    let draft = match id {
        None => Draft {
            date: mdy(&s.today),
            num: String::new(),
            payee: String::new(),
            cat: String::new(),
            split: None,
            out: String::new(),
            inn: String::new(),
            clr: Clr::No,
            memo: String::new(),
        },
        Some(id) => match a.txn(id) {
            Some(t) => draft_from(t),
            None => return,
        },
    };
    let acct = a.id.clone();
    if id.is_some() {
        s.list_mut().sel = id;
    }
    s.ui.edit = Some(Edit { id, acct, draft, error: String::new(), hint: None });
    s.ui.msg = None;
    s.focus_field("edit.date");
    s.reply().reveal = Some(".editbar".into());
}

fn cancel_edit(s: &mut Session) {
    let was_new = s.ui.edit.as_ref().is_some_and(|e| e.id.is_none());
    s.ui.edit = None;
    s.ui.split = None;
    if !was_new {
        s.focus_row();
    }
}

fn fail(s: &mut Session, msg: String, field: Option<&str>) {
    if let Some(e) = &mut s.ui.edit {
        e.error = msg;
    }
    s.reply().reveal = Some(".editbar".into());
    if let Some(f) = field {
        let name = format!("edit.{f}");
        s.focus_field(&name);
        s.reply().invalid = Some(name);
    }
}

fn amounts(d: &Draft) -> (Option<i64>, Option<i64>) {
    (parse_amount(&d.out), parse_amount(&d.inn))
}

/// The account a transaction being edited belongs to.
pub fn edit_account(s: &Session) -> Option<usize> {
    let acct = &s.ui.edit.as_ref()?.acct;
    s.book.accounts.iter().position(|a| &a.id == acct)
}

fn save_edit(s: &mut Session) {
    let (Some(ai), Some(e)) = (edit_account(s), s.ui.edit.as_ref()) else { return };
    let a = &s.book.accounts[ai];
    let (out_l, in_l) = a.labels();
    let d = &e.draft;
    let Some(date) = parse_date(&d.date, &s.today) else {
        return fail(s, "Type the date as month/day/year, for example 12/10/2026.".into(), Some("date"));
    };
    let payee = d.payee.trim().to_string();
    if payee.is_empty() {
        return fail(s, "Type who the payee is.".into(), Some("payee"));
    }
    let (o, i) = amounts(d);
    let Some(o) = o else {
        return fail(s, format!("Type the {} as a number, for example 68.40.", out_l.to_lowercase()), Some("out"));
    };
    let Some(i) = i else {
        return fail(s, format!("Type the {} as a number, for example 68.40.", in_l.to_lowercase()), Some("in"));
    };
    if o != 0 && i != 0 {
        return fail(s, format!("Use either {out_l} or {in_l}, not both."), Some("out"));
    }
    let amt = i - o;
    if amt == 0 {
        return fail(s, format!("Type an amount under {out_l} or {in_l}."), Some("out"));
    }
    if let Some(lines) = &d.split {
        let sum = crate::format::total(lines.iter().map(|l| l.amt));
        if sum != amt {
            let msg = format!(
                "The split lines add up to {}, but the amount is {}. Open Split… to fix it.",
                m(sum.abs()),
                m(amt.abs())
            );
            return fail(s, msg, None);
        }
    }
    let cat = d.cat.trim().to_string();
    if let Some(e) = s.book.txn_problem(&Txn { cat: cat.clone(), split: d.split.clone(), ..Txn::default() }, &a.id) {
        let (field, fix) =
            if d.split.is_none() { (Some("cat"), "") } else { (None, " Open Split… to change that line.") };
        return fail(s, e + fix, field);
    }
    let (edit_id, num, split, memo) = (e.id, d.num.trim().to_string(), d.split.clone(), d.memo.trim().to_string());
    s.push_undo(&match edit_id {
        None => format!("adding “{payee}”"),
        Some(_) => format!("the change to “{payee}”"),
    });
    let mut t = match edit_id {
        Some(id) => s.book.accounts[ai].txn(id).cloned().expect("the edited transaction exists"),
        None => Txn { id: s.book.next_id(), hand: true, ..Txn::default() },
    };
    let id = t.id;
    t.unrev = None;
    t.date = date;
    t.num = num;
    t.payee = payee.clone();
    t.memo = memo;
    t.cat = if split.is_some() { String::new() } else { cat };
    t.split = split;
    t.amt = amt;
    s.book.put_txn(ai, t);
    s.ui.edit = None;
    s.list_mut().sel = Some(id);
    let verb = if edit_id.is_none() { "Added" } else { "Saved" };
    s.say(&format!("{verb} “{payee}”, {}.", m(amt.abs())), true);
    s.focus_row();
}

/// A new transaction whose payee was used before takes that payee's last category and amount.
fn autofill(s: &mut Session) {
    let Some(e) = &s.ui.edit else { return };
    let d = &e.draft;
    if e.id.is_some() || !d.cat.is_empty() || !d.out.is_empty() || !d.inn.is_empty() || d.split.is_some() {
        return;
    }
    let want = d.payee.trim().to_lowercase();
    let cur = Some(e.acct.clone());
    let mut last: Option<&Txn> = None;
    let order = s
        .book
        .accounts
        .iter()
        .filter(|a| Some(&a.id) == cur.as_ref())
        .chain(s.book.accounts.iter().filter(|a| Some(&a.id) != cur.as_ref()));
    for a in order {
        for t in &a.txns {
            if t.payee.to_lowercase() == want && last.is_none_or(|l| t.date >= l.date) {
                last = Some(t);
            }
        }
    }
    let Some(t) = last.cloned() else { return };
    let e = s.ui.edit.as_mut().unwrap();
    e.draft.payee = t.payee.clone();
    e.draft.cat = t.cat.clone();
    e.draft.split = t.split.clone();
    e.draft.out = if t.amt < 0 { m(-t.amt) } else { String::new() };
    e.draft.inn = if t.amt > 0 { m(t.amt) } else { String::new() };
    e.error.clear();
    e.hint = Some(format!("Filled in from your last “{}” transaction. Change anything that differs.", t.payee));
    s.focus_field(if t.amt < 0 { "edit.out" } else { "edit.in" });
}

/// Shows or hides the details panel; it belongs to an account's register.
pub fn toggle_details(s: &mut Session) {
    if s.ui.view != View::Account || s.cur().is_none() {
        return s.say_plain("Open an account’s register to see a transaction’s details.");
    }
    s.ui.details = !s.ui.details;
}

pub fn toggle_cleared(s: &mut Session, id: i64) {
    let Some(ai) = list::account_of(s, id) else { return };
    let Some(t) = s.book.accounts[ai].txn(id) else { return };
    if !list::shown(s, id) {
        return s.say_plain("Click a transaction first.");
    }
    let payee = t.payee.clone();
    if t.clr == Clr::Reconciled {
        return s.say_plain(&format!("“{payee}” is reconciled. To change it, click its R mark first."));
    }
    s.push_undo(&format!("the cleared mark on “{payee}”"));
    let t = s.book.accounts[ai].txns.iter_mut().find(|t| t.id == id).unwrap();
    t.clr = if t.clr == Clr::No { Clr::Cleared } else { Clr::No };
    s.list_mut().sel = Some(id);
    s.focus_row();
}

fn unreconcile(s: &mut Session, id: i64) {
    let Some(ai) = list::account_of(s, id) else { return };
    let Some(payee) = s.book.accounts[ai].txn(id).map(|t| t.payee.clone()) else { return };
    s.push_undo(&format!("unmarking “{payee}” as reconciled"));
    s.book.accounts[ai].txns.iter_mut().find(|t| t.id == id).unwrap().clr = Clr::Cleared;
    s.list_mut().sel = Some(id);
    s.say(
        &format!("“{payee}” is no longer marked reconciled. It stays cleared, and the next reconcile will list it."),
        true,
    );
    s.focus_row();
}

fn line_links(t: &Txn) -> Vec<String> {
    t.split.iter().flatten().filter_map(|l| l.link.clone()).collect()
}

/// When `t` is the leg of one line of a split in another account, says so: that split is where it changes.
fn split_leg(s: &Session, t: &Txn) -> Option<String> {
    let (ai, src) = s.book.split_of(t)?;
    Some(format!("This is one line of a split in {}: “{}” on {}.", s.book.accounts[ai].name, src.payee, mdy(&src.date)))
}

pub fn delete_selected(s: &mut Session) {
    let Some((ai, sel)) = list::picked(s) else { return };
    let a = &s.book.accounts[ai];
    let t = a.txn(sel).cloned().unwrap();
    if a.closed {
        return;
    }
    if !list::shown(s, sel) {
        return s.say_plain("Click a transaction first.");
    }
    if let Some(note) = split_leg(s, &t) {
        return s.say_plain(&format!("{note} To delete it, remove that line there."));
    }
    s.push_undo(&format!("deleting “{}”, {}", t.payee, m(t.amt.abs())));
    let before = list::ids(s);
    let other = s.book.find_linked(t.link.as_deref(), t.id).map(|(oa, ot)| {
        let name = s.book.accounts[oa].name.clone();
        s.book.accounts[oa].txns.remove(ot);
        name
    });
    s.book.accounts[ai].txns.retain(|x| x.id != sel);
    let legs = line_links(&t);
    let n_legs = s
        .book
        .accounts
        .iter()
        .flat_map(|a| &a.txns)
        .filter(|x| x.link.as_ref().is_some_and(|l| legs.contains(l)))
        .count();
    s.book.drop_legs(&legs);
    list::reselect(s, &before);
    let mut text = format!("Deleted “{}”, {}", t.payee, m(t.amt.abs()));
    if let Some(n) = other {
        text += &format!(", and its transfer in {n}");
    }
    match n_legs {
        0 => {}
        1 => text += ", and its transfer in the other account",
        n => text += &format!(", and its {n} transfers in other accounts"),
    }
    text.push('.');
    if t.clr == Clr::Reconciled {
        text += " It had been reconciled, so the reconciled balance changed by that much.";
    }
    s.say(&text, true);
    s.focus_row();
}

/// Quicken's Duplicate Transaction (Cmd-D): a new, uncleared copy on the same date, opened for editing.
pub fn duplicate_selected(s: &mut Session) {
    let Some((ai, sel)) = list::picked(s) else { return };
    let a = &s.book.accounts[ai];
    let t = a.txn(sel).cloned().unwrap();
    if a.closed {
        return;
    }
    if !list::shown(s, sel) {
        return s.say_plain("Click a transaction first.");
    }
    if let Some(e) = s.book.txn_problem(&t, &a.id) {
        return s.say_plain(&format!("This can’t be duplicated: {e}"));
    }
    s.push_undo(&format!("duplicating “{}”", t.payee));
    let id = s.book.next_id();
    let c = Txn {
        id,
        clr: Clr::No,
        hand: true,
        link: None,
        num: String::new(),
        unrev: None,
        dl: None,
        fitid: None,
        qid: None,
        ..t.clone()
    };
    s.book.put_txn(ai, c);
    s.list_mut().sel = Some(id);
    start_edit(s, Some(id));
    s.say(&format!("Duplicated “{}”, {}.", t.payee, m(t.amt.abs())), true);
}

pub fn show_downloads(s: &mut Session, status: &str) {
    s.list_mut().filters = Filters::default();
    s.list_mut().filters.set("status", status);
    s.list_mut().sel = list::rows(s).first().map(|(_, t)| t.id);
    s.focus_row();
}

/// Marks one transaction from the bank as reviewed, or every one in the account when `id` is None.
pub fn mark_reviewed(s: &mut Session, id: Option<i64>) {
    let Some(ai) = s.cur_index() else { return };
    let ids: Vec<i64> = s.book.accounts[ai]
        .txns
        .iter()
        .filter(|t| t.unrev.is_some() && id.is_none_or(|i| i == t.id))
        .map(|t| t.id)
        .collect();
    let Some(first) = ids.first().and_then(|&i| s.book.accounts[ai].txn(i)) else {
        return s.say_plain("Everything from the bank has been reviewed.");
    };
    s.push_undo(&if ids.len() == 1 {
        format!("marking “{}” as reviewed", first.payee)
    } else {
        format!("marking {} transactions as reviewed", ids.len())
    });
    for t in s.book.accounts[ai].txns.iter_mut().filter(|t| ids.contains(&t.id)) {
        t.unrev = None;
    }
    if let Some(i) = id {
        s.list_mut().sel = Some(i);
    }
    s.say(
        &if ids.len() == 1 {
            "Marked as reviewed.".into()
        } else {
            format!("Marked {} transactions as reviewed.", ids.len())
        },
        true,
    );
}

/* ---------- split window ---------- */

fn open_split(s: &mut Session) {
    let Some(e) = &s.ui.edit else { return };
    let d = &e.draft;
    let (o, i) = amounts(d);
    let total = match (o, i) {
        (Some(o), Some(i)) => i - o,
        _ => 0,
    };
    let sign = if total > 0 || (!d.inn.is_empty() && d.out.is_empty()) { 1 } else { -1 };
    let raw = |amt: i64| if amt != 0 { m(amt * sign) } else { String::new() };
    let lines = match &d.split {
        Some(ls) => ls
            .iter()
            .map(|l| SplitLine {
                cat: l.cat.clone(),
                memo: l.memo.clone(),
                raw: raw(l.amt),
                link: l.link.clone(),
                extra: l.extra.clone(),
            })
            .collect(),
        None => vec![
            SplitLine { cat: d.cat.clone(), memo: String::new(), raw: raw(total), link: None, extra: Map::new() },
            SplitLine { cat: String::new(), memo: String::new(), raw: String::new(), link: None, extra: Map::new() },
        ],
    };
    s.ui.split = Some(SplitDlg { lines, total, sign });
    s.focus("#split-dlg input", false);
}

/// A line's amount in signed cents, or None when it isn't a number.
pub fn line_amt(d: &SplitDlg, l: &SplitLine) -> Option<i64> {
    parse_amount(&l.raw).map(|v| v * d.sign)
}

/// (sum of the lines, whether any amount isn't a number).
pub fn split_sum(d: &SplitDlg) -> (i64, bool) {
    let mut bad = false;
    let mut sum = 0;
    for l in &d.lines {
        match line_amt(d, l) {
            Some(v) => sum = crate::format::total([sum, v]),
            None => bad = true,
        }
    }
    (sum, bad)
}

pub fn add_split_line(s: &mut Session) {
    if let Some(d) = &mut s.ui.split {
        d.lines.push(SplitLine {
            cat: String::new(),
            memo: String::new(),
            raw: String::new(),
            link: None,
            extra: Map::new(),
        });
        let n = d.lines.len() - 1;
        s.focus(&format!("[name=\"split.{n}.cat\"]"), false);
    }
}

fn close_split(s: &mut Session, apply: bool) {
    let Some(d) = s.ui.split.take() else { return };
    if apply {
        let (sum, bad) = split_sum(&d);
        if bad || sum != d.total {
            s.ui.split = Some(d);
            return;
        }
        let lines: Vec<Line> = d
            .lines
            .iter()
            .filter(|l| !l.cat.trim().is_empty() || !l.memo.trim().is_empty() || line_amt(&d, l).unwrap_or(0) != 0)
            .map(|l| Line {
                cat: l.cat.trim().into(),
                memo: l.memo.trim().into(),
                amt: line_amt(&d, l).unwrap_or(0),
                link: l.link.clone(),
                extra: l.extra.clone(),
            })
            .collect();
        if let Some(e) = &mut s.ui.edit {
            if lines.len() <= 1 {
                e.draft.split = None;
                if let Some(l) = lines.first() {
                    if !l.cat.is_empty() {
                        e.draft.cat = l.cat.clone();
                    }
                }
            } else {
                e.draft.split = Some(lines);
            }
            e.draft.out = if d.total < 0 { m(-d.total) } else { String::new() };
            e.draft.inn = if d.total > 0 { m(d.total) } else { String::new() };
            e.error.clear();
        }
    }
    s.focus(".editbar [data-save]", false);
}

pub fn is_transfer_row(t: &Txn) -> bool {
    t.split.is_none() && is_xfer(&t.cat)
}

#[cfg(test)]
mod tests;
