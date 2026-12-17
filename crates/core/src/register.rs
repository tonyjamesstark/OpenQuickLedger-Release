//! The register's actions: selecting, editing and saving transactions, splits, cleared marks, filters, undo.

use serde_json::Map;

use crate::controller::{Draft, Edit, Intent, Request, Session, SplitDlg, SplitLine, View};
use crate::format::{date_key, m, mdy, parse_amount, parse_date};
use crate::model::{is_xfer, xfer_target, Filters, Line, Txn};

/// Handles the register's intents; false when `i` isn't one of them.
pub fn handle(s: &mut Session, i: &Intent, req: &Request) -> bool {
    match i {
        Intent::Open { view } => {
            if !s.blocked_by_edit() {
                s.ui.view = *view;
                s.ui.msg = None;
            }
        }
        Intent::OpenAccount { id } => {
            if !s.blocked_by_edit() {
                open_account(s, id);
            }
        }
        Intent::ToggleHidden => s.ui.show_hidden = !s.ui.show_hidden,
        Intent::ToggleDetails => toggle_details(s),
        Intent::Sort { col } if SORTS.contains(&col.as_str()) => {
            s.ui.sort = if s.ui.sort.0 == *col { (col.clone(), !s.ui.sort.1) } else { (col.clone(), false) };
            s.focus(&format!("[data-sort=\"{col}\"]"), false);
        }
        Intent::GoTo { id } => {
            if !s.blocked_by_edit() {
                crate::all::open_in_register(s, *id);
            }
        }
        Intent::Select { id } => {
            if !s.blocked_by_edit() {
                s.ui.sel = Some(*id);
                s.focus_row();
            }
        }
        Intent::Move { step } => move_sel(s, *step),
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
        Intent::Filter { key } => {
            let v = req.fields.get(&format!("filter.{key}")).cloned().unwrap_or_default();
            s.ui.filters.set(key, &v);
            if key != "q" {
                s.focus(&format!("[name=\"filter.{key}\"]"), false);
            }
        }
        Intent::ResetFilters => s.ui.filters = Filters::default(),
        Intent::ClearSearch => {
            s.ui.filters.q.clear();
            s.reply().values.insert("filter.q".into(), String::new());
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

pub fn open_account(s: &mut Session, id: &str) {
    s.ui.view = View::Account;
    s.ui.id = Some(id.to_string());
    s.ui.sel = None;
    s.ui.msg = None;
    s.ui.filters = Filters::default();
}

/// The transactions the filters show, with the one being edited always kept.
pub fn visible(s: &Session) -> Vec<&Txn> {
    let Some(a) = s.cur() else { return vec![] };
    let editing = s.ui.edit.as_ref().and_then(|e| e.id);
    let mut v: Vec<&Txn> = a.txns.iter().filter(|t| s.ui.filters.shows(t, a, &s.today) || Some(t.id) == editing).collect();
    let (col, back) = (s.ui.sort.0.as_str(), s.ui.sort.1);
    if col == "date" {
        if back {
            v.reverse();
        }
        return v;
    }
    v.sort_by(|x, y| {
        let (bx, kx) = sort_key(col, x);
        let (by, ky) = sort_key(col, y);
        bx.cmp(&by).then_with(|| if back { ky.cmp(&kx) } else { kx.cmp(&ky) })
    });
    v
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Key {
    N(i64),
    S(String),
}

/// (blank, key): blank cells sort last either way; ties keep date order.
pub(crate) fn sort_key(col: &str, t: &Txn) -> (bool, Key) {
    let text = |x: &str| (x.is_empty(), Key::S(x.to_lowercase()));
    match col {
        "num" => match t.num.trim().parse::<i64>() {
            Ok(n) => (false, Key::N(n)),
            Err(_) => text(t.num.trim()),
        },
        "payee" => text(&t.payee),
        "cat" => text(&t.cat_text()),
        "out" => (t.amt >= 0, Key::N(-t.amt)),
        "in" => (t.amt <= 0, Key::N(t.amt)),
        _ => (false, Key::N(match t.clr.as_str() { "" => 0, "c" => 1, _ => 2 })),
    }
}

pub const SORTS: [&str; 7] = ["date", "num", "payee", "cat", "out", "in", "clr"];

/// The running balance only reads true in date order.
pub fn by_date(s: &Session) -> bool {
    s.ui.sort.0 == "date"
}

fn move_sel(s: &mut Session, step: i64) {
    let ids: Vec<i64> = visible(s).iter().map(|t| t.id).collect();
    if ids.is_empty() {
        return;
    }
    let i = s.ui.sel.and_then(|sel| ids.iter().position(|&x| x == sel));
    let n = match i {
        None if step > 0 => 0,
        None => ids.len() - 1,
        Some(i) => (i as i64 + step).clamp(0, ids.len() as i64 - 1) as usize,
    };
    s.ui.sel = Some(ids[n]);
    s.focus_row();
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
        clr: t.clr.clone(),
        memo: t.memo.clone(),
    }
}

pub fn start_edit(s: &mut Session, id: Option<i64>) {
    let Some((closed, name)) = s.cur().map(|a| (a.closed, a.name.clone())) else { return };
    if closed {
        return s.say_plain(&if s.ui.view == View::All { format!("{name} is closed. Open it and click Reopen account to make changes.") }
            else { "This account is closed. Click Reopen account above to make changes.".into() });
    }
    if s.blocked_by_edit() {
        return;
    }
    if let Some(note) = id.and_then(|id| s.cur().and_then(|a| a.txn(id))).and_then(|t| split_leg(s, t)) {
        s.ui.sel = id;
        return s.say_plain(&format!("{note} Change it there."));
    }
    let a = s.cur().unwrap();
    let draft = match id {
        None => Draft { date: mdy(&s.today), num: String::new(), payee: String::new(), cat: String::new(), split: None,
            out: String::new(), inn: String::new(), clr: String::new(), memo: String::new() },
        Some(id) => match a.txn(id) {
            Some(t) => draft_from(t),
            None => return,
        },
    };
    if id.is_some() {
        s.ui.sel = id;
    }
    s.ui.edit = Some(Edit { id, draft, error: String::new(), hint: None });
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

fn save_edit(s: &mut Session) {
    let (Some(ai), Some(e)) = (s.cur_index(), s.ui.edit.as_ref()) else { return };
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
            let msg = format!("The split lines add up to {}, but the amount is {}. Open Split… to fix it.",
                m(sum.abs()), m(amt.abs()));
            return fail(s, msg, None);
        }
    }
    let cat = d.cat.trim().to_string();
    let cats: Vec<&str> = match &d.split {
        None => vec![cat.as_str()],
        Some(ls) => ls.iter().map(|l| l.cat.as_str()).collect(),
    };
    for c in cats {
        if let Some(name) = xfer_target(c) {
            let field = if d.split.is_none() { Some("cat") } else { None };
            let fix = if d.split.is_none() { "" } else { " Open Split… to change that line." };
            match s.book.acct_by_name(name) {
                Some(t) if t.id != a.id && t.closed => {
                    let msg = format!("{} is closed. Reopen it first, or choose another account.{fix}", t.name);
                    return fail(s, msg, field);
                }
                Some(t) if t.id != a.id => {}
                _ => {
                    let msg = format!("There is no other account called “{name}”. Choose one from the list.{fix}");
                    return fail(s, msg, field);
                }
            }
        }
    }
    let (edit_id, num, split, memo) = (e.id, d.num.trim().to_string(), d.split.clone(), d.memo.trim().to_string());
    s.push_undo(&match edit_id {
        None => format!("adding “{payee}”"),
        Some(_) => format!("the change to “{payee}”"),
    });
    let id = match edit_id {
        Some(id) => id,
        None => {
            let id = s.book.next_id();
            s.book.accounts[ai].txns.push(Txn { id, date: String::new(), num: String::new(), payee: String::new(),
                cat: String::new(), amt: 0, clr: String::new(), hand: true, link: None, memo: String::new(),
                split: None, unrev: None, dl: None, bank: None, fitid: None, extra: Map::new() });
            id
        }
    };
    let t = s.book.accounts[ai].txns.iter_mut().find(|t| t.id == id).expect("the edited transaction exists");
    let was = line_links(t);
    t.unrev = None;
    t.date = date;
    t.num = num;
    t.payee = payee.clone();
    t.memo = memo;
    t.cat = if split.is_some() { String::new() } else { cat };
    t.split = split;
    t.amt = amt;
    s.book.sync_transfer(ai, id);
    s.book.drop_legs(&was);
    s.book.accounts[ai].sort_txns();
    s.ui.edit = None;
    s.ui.sel = Some(id);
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
    let cur = s.ui.id.clone();
    let mut last: Option<&Txn> = None;
    let order = s.book.accounts.iter().filter(|a| Some(&a.id) == cur.as_ref())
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
    let Some(ai) = s.cur_index() else { return };
    let Some(t) = s.book.accounts[ai].txn(id) else { return };
    let payee = t.payee.clone();
    if t.clr == "R" {
        return s.say_plain(&format!("“{payee}” is reconciled. To change it, click its R mark first."));
    }
    s.push_undo(&format!("the cleared mark on “{payee}”"));
    let t = s.book.accounts[ai].txns.iter_mut().find(|t| t.id == id).unwrap();
    t.clr = if t.clr.is_empty() { "c".into() } else { String::new() };
    s.ui.sel = Some(id);
    s.focus_row();
}

fn unreconcile(s: &mut Session, id: i64) {
    let Some(ai) = s.cur_index() else { return };
    let Some(payee) = s.book.accounts[ai].txn(id).map(|t| t.payee.clone()) else { return };
    s.push_undo(&format!("unmarking “{payee}” as reconciled"));
    s.book.accounts[ai].txns.iter_mut().find(|t| t.id == id).unwrap().clr = "c".into();
    s.ui.sel = Some(id);
    s.say(&format!("“{payee}” is no longer marked reconciled. It stays cleared, and the next reconcile will list it."), true);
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
    let (Some(ai), Some(sel)) = (s.cur_index(), s.ui.sel) else { return };
    let a = &s.book.accounts[ai];
    let Some(t) = a.txn(sel).cloned() else { return };
    if a.closed {
        return;
    }
    if let Some(note) = split_leg(s, &t) {
        return s.say_plain(&format!("{note} To delete it, remove that line there."));
    }
    s.push_undo(&format!("deleting “{}”, {}", t.payee, m(t.amt.abs())));
    let vis: Vec<i64> = visible(s).iter().map(|x| x.id).collect();
    let at = vis.iter().position(|&x| x == sel);
    let next = at.and_then(|i| vis.get(i + 1).or(i.checked_sub(1).and_then(|j| vis.get(j)))).copied();
    let other = s.book.find_linked(t.link.as_deref(), t.id).map(|(oa, ot)| {
        let name = s.book.accounts[oa].name.clone();
        s.book.accounts[oa].txns.remove(ot);
        name
    });
    s.book.accounts[ai].txns.retain(|x| x.id != sel);
    let legs = line_links(&t);
    let n_legs = s.book.accounts.iter().flat_map(|a| &a.txns).filter(|x| x.link.as_ref().is_some_and(|l| legs.contains(l))).count();
    s.book.drop_legs(&legs);
    s.ui.sel = next;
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
    if t.clr == "R" {
        text += " It had been reconciled, so the reconciled balance changed by that much.";
    }
    s.say(&text, true);
    s.focus_row();
}

/// Quicken's Duplicate Transaction (Cmd-D): a new, uncleared copy on the same date, opened for editing.
pub fn duplicate_selected(s: &mut Session) {
    let (Some(ai), Some(sel)) = (s.cur_index(), s.ui.sel) else { return };
    let a = &s.book.accounts[ai];
    let Some(t) = a.txn(sel).cloned() else { return };
    if a.closed {
        return;
    }
    s.push_undo(&format!("duplicating “{}”", t.payee));
    let id = s.book.next_id();
    let c = Txn { id, clr: String::new(), hand: true, link: None, num: String::new(), unrev: None, dl: None, fitid: None, ..t.clone() };
    s.book.accounts[ai].txns.push(c);
    s.book.sync_transfer(ai, id);
    s.book.accounts[ai].sort_txns();
    s.ui.sel = Some(id);
    start_edit(s, Some(id));
    s.say(&format!("Duplicated “{}”, {}.", t.payee, m(t.amt.abs())), true);
}

pub fn show_downloads(s: &mut Session, status: &str) {
    s.ui.filters = Filters::default();
    s.ui.filters.set("status", status);
    s.ui.sel = visible(s).first().map(|t| t.id);
    s.focus_row();
}

/// Marks one transaction from the bank as reviewed, or every one in the account when `id` is None.
pub fn mark_reviewed(s: &mut Session, id: Option<i64>) {
    let Some(ai) = s.cur_index() else { return };
    let ids: Vec<i64> = s.book.accounts[ai].txns.iter()
        .filter(|t| t.unrev.is_some() && id.is_none_or(|i| i == t.id)).map(|t| t.id).collect();
    let Some(first) = ids.first().and_then(|&i| s.book.accounts[ai].txn(i)) else {
        return s.say_plain("Everything from the bank has been reviewed.");
    };
    s.push_undo(&if ids.len() == 1 { format!("marking “{}” as reviewed", first.payee) }
        else { format!("marking {} transactions as reviewed", ids.len()) });
    for t in s.book.accounts[ai].txns.iter_mut().filter(|t| ids.contains(&t.id)) {
        t.unrev = None;
    }
    if let Some(i) = id {
        s.ui.sel = Some(i);
    }
    s.say(&if ids.len() == 1 { "Marked as reviewed.".into() } else { format!("Marked {} transactions as reviewed.", ids.len()) }, true);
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
        Some(ls) => ls.iter().map(|l| SplitLine { cat: l.cat.clone(), memo: l.memo.clone(), raw: raw(l.amt), link: l.link.clone(), extra: l.extra.clone() }).collect(),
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
        d.lines.push(SplitLine { cat: String::new(), memo: String::new(), raw: String::new(), link: None, extra: Map::new() });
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
        let lines: Vec<Line> = d.lines.iter()
            .filter(|l| !l.cat.trim().is_empty() || !l.memo.trim().is_empty() || line_amt(&d, l).unwrap_or(0) != 0)
            .map(|l| Line { cat: l.cat.trim().into(), memo: l.memo.trim().into(), amt: line_amt(&d, l).unwrap_or(0), link: l.link.clone(), extra: l.extra.clone() })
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
mod tests {
    use crate::controller::tests::{go, sample, with};
    use crate::controller::Intent;

    #[test]
    fn add_undo_redo() {
        let mut s = sample();
        let n = s.cur().unwrap().txns.len();
        go(&mut s, Intent::Edit { id: None });
        with(&mut s, Intent::SaveEdit, &[("edit.date", "12/9/2026"), ("edit.payee", "Chevron"), ("edit.out", "61.20")]);
        assert_eq!(s.cur().unwrap().txns.len(), n + 1);
        assert_eq!(s.ui.msg.as_ref().unwrap().text, "Added “Chevron”, 61.20.");
        go(&mut s, Intent::Undo);
        assert_eq!(s.cur().unwrap().txns.len(), n);
        go(&mut s, Intent::Redo);
        assert_eq!(s.cur().unwrap().txns.len(), n + 1);
        assert_eq!(s.ui.msg.as_ref().unwrap().text, "Redid adding “Chevron”.");
    }

    #[test]
    fn bad_input_is_refused_in_plain_words() {
        let mut s = sample();
        go(&mut s, Intent::Edit { id: None });
        let r = with(&mut s, Intent::SaveEdit, &[("edit.payee", "Test")]);
        assert!(s.ui.edit.as_ref().unwrap().error.contains("Type an amount under Payment or Deposit"));
        assert_eq!(r.invalid.as_deref(), Some("edit.out"));
        with(&mut s, Intent::SaveEdit, &[("edit.date", "13/45/2026"), ("edit.out", "5")]);
        assert!(s.ui.edit.as_ref().unwrap().error.contains("month/day/year"));
    }

    #[test]
    fn a_split_keeps_its_lines_unknown_fields_through_the_split_window() {
        let mut s = sample();
        let id = s.cur().unwrap().txns.iter().find(|t| t.split.is_some()).unwrap().id;
        let ai = s.cur_index().unwrap();
        let t = s.book.accounts[ai].txns.iter_mut().find(|t| t.id == id).unwrap();
        t.split.as_mut().unwrap()[0].extra.insert("future".into(), 1.into());
        go(&mut s, Intent::Edit { id: Some(id) });
        go(&mut s, Intent::OpenSplit { id: Some(id) });
        go(&mut s, Intent::SplitDone);
        go(&mut s, Intent::SaveEdit);
        let t = s.cur().unwrap().txn(id).unwrap();
        assert!(s.ui.edit.is_none() && s.ui.split.is_none());
        assert_eq!(t.split.as_ref().unwrap()[0].extra.get("future"), Some(&1.into()));
    }

    #[test]
    fn a_transfer_line_in_a_split_moves_the_money_and_its_leg_points_back() {
        let mut s = sample();
        let sav = |s: &crate::controller::Session| s.book.acct("sav").unwrap().balance();
        let sav0 = sav(&s);
        go(&mut s, Intent::Edit { id: None });
        with(&mut s, Intent::OpenSplit { id: None }, &[("edit.date", "12/9/2026"), ("edit.payee", "Paycheck"), ("edit.in", "500.00")]);
        with(&mut s, Intent::SplitDone, &[("split.0.cat", "Income: Pension"), ("split.0.amt", "700.00"),
            ("split.1.cat", "Transfer: BofA Savings"), ("split.1.memo", "rainy day"), ("split.1.amt", "-200.00")]);
        go(&mut s, Intent::SaveEdit);
        assert!(s.ui.edit.is_none(), "{:?}", s.ui.edit.as_ref().map(|e| &e.error));
        assert_eq!(sav(&s), sav0 + 20000);
        let id = s.ui.sel.unwrap();

        go(&mut s, Intent::OpenAccount { id: "sav".into() });
        let leg = s.cur().unwrap().txns.iter().find(|t| t.memo == "rainy day").unwrap().id;
        go(&mut s, Intent::Edit { id: Some(leg) });
        assert!(s.ui.edit.is_none());
        assert_eq!(s.ui.msg.as_ref().unwrap().text, "This is one line of a split in BofA Checking: “Paycheck” on 12/9/2026. Change it there.");
        go(&mut s, Intent::Select { id: leg });
        crate::register::delete_selected(&mut s);
        assert_eq!(sav(&s), sav0 + 20000, "the leg is not deleted on its own");

        go(&mut s, Intent::OpenAccount { id: "chk".into() });
        go(&mut s, Intent::Select { id });
        crate::register::delete_selected(&mut s);
        assert_eq!(sav(&s), sav0);
        assert_eq!(s.ui.msg.as_ref().unwrap().text, "Deleted “Paycheck”, 500.00, and its transfer in the other account.");
    }

    #[test]
    fn a_split_line_to_an_account_that_isnt_there_is_refused() {
        let mut s = sample();
        go(&mut s, Intent::Edit { id: None });
        with(&mut s, Intent::OpenSplit { id: None }, &[("edit.payee", "Paycheck"), ("edit.in", "500.00")]);
        with(&mut s, Intent::SplitDone, &[("split.0.cat", "Income: Pension"), ("split.0.amt", "700.00"),
            ("split.1.cat", "Transfer: Nowhere"), ("split.1.amt", "-200.00")]);
        go(&mut s, Intent::SaveEdit);
        assert_eq!(s.ui.edit.as_ref().unwrap().error,
            "There is no other account called “Nowhere”. Choose one from the list. Open Split… to change that line.");
    }

    #[test]
    fn a_memo_is_saved_and_shown_in_the_details() {
        let mut s = sample();
        let region = |r: &crate::controller::Reply| r.regions.iter().find(|(k, _)| k == "details").map(|(_, h)| h.clone());
        let id = s.cur().unwrap().txns.iter().find(|t| t.split.is_none() && t.memo.is_empty()).unwrap().id;
        go(&mut s, Intent::Edit { id: Some(id) });
        with(&mut s, Intent::SaveEdit, &[("edit.memo", "  birthday cake  ")]);
        assert_eq!(s.cur().unwrap().txn(id).unwrap().memo, "birthday cake");

        let r = go(&mut s, Intent::ToggleDetails);
        let h = region(&r).expect("details shown");
        assert!(h.contains("birthday cake"), "{h}");
        go(&mut s, Intent::Edit { id: Some(id) });
        let r = with(&mut s, Intent::SaveEdit, &[("edit.memo", "")]);
        assert!(region(&r).unwrap_or_default().contains(">None<"));

        go(&mut s, Intent::ToggleDetails);
        assert!(!s.ui.details);
        go(&mut s, Intent::Open { view: crate::controller::View::All });
        go(&mut s, Intent::ToggleDetails);
        assert!(!s.ui.details);
        assert_eq!(s.ui.msg.as_ref().unwrap().text, "Open an account’s register to see a transaction’s details.");
    }

    #[test]
    fn a_split_leg_in_the_details_goes_back_to_its_split() {
        let mut s = sample();
        go(&mut s, Intent::OpenAccount { id: "mort".into() });
        let leg = s.cur().unwrap().txns.iter().rev().find(|t| t.link.is_some() && s.book.split_of(t).is_some()).unwrap().id;
        go(&mut s, Intent::Select { id: leg });
        let r = go(&mut s, Intent::ToggleDetails);
        let h = &r.regions.iter().find(|(k, _)| k == "details").unwrap().1;
        assert!(h.contains("One line of a split in BofA Checking."), "{h}");
        assert!(h.contains("disabled"), "Edit is off for a leg: {h}");
        let (_, src) = s.book.split_of(s.cur().unwrap().txn(leg).unwrap()).unwrap();
        let src = src.id;
        go(&mut s, Intent::GoTo { id: src });
        assert_eq!(s.cur().unwrap().id, "chk");
        assert_eq!(s.ui.sel, Some(src));
    }

    #[test]
    fn a_column_header_sorts_with_blanks_last_either_way() {
        let mut s = sample();
        let order = |s: &crate::controller::Session| crate::register::visible(s).iter().map(|t| t.amt).collect::<Vec<_>>();
        go(&mut s, Intent::Sort { col: "out".into() });
        let up = order(&s);
        let pays: Vec<i64> = up.iter().copied().take_while(|&a| a < 0).collect();
        assert!(pays.windows(2).all(|w| w[0] >= w[1]), "smallest payment first: {pays:?}");
        assert!(up[pays.len()..].iter().all(|&a| a >= 0), "deposits after every payment");
        go(&mut s, Intent::Sort { col: "out".into() });
        let down = order(&s);
        assert!(down[..pays.len()].windows(2).all(|w| w[0] <= w[1]), "largest payment first");
        assert!(down[pays.len()..].iter().all(|&a| a >= 0), "deposits still last");
        let r = go(&mut s, Intent::Sort { col: "payee".into() });
        assert!(r.regions.iter().any(|(k, h)| k == "sheet" && h.contains("aria-sort=\"ascending\"")));
        let names: Vec<String> = crate::register::visible(&s).iter().map(|t| t.payee.to_lowercase()).collect();
        assert!(names.windows(2).all(|w| w[0] <= w[1]));
        go(&mut s, Intent::Sort { col: "nonsense".into() });
        assert_eq!(s.ui.sort.0, "payee");
        go(&mut s, Intent::Sort { col: "date".into() });
        let ids: Vec<i64> = crate::register::visible(&s).iter().map(|t| t.id).collect();
        assert_eq!(ids, s.cur().unwrap().txns.iter().map(|t| t.id).collect::<Vec<_>>());
    }

    #[test]
    fn a_reconciled_row_keeps_its_mark() {
        let mut s = sample();
        let id = s.cur().unwrap().txns.iter().find(|t| t.clr == "R").unwrap().id;
        go(&mut s, Intent::ToggleCleared { id });
        assert_eq!(s.cur().unwrap().txn(id).unwrap().clr, "R");
    }

    #[test]
    fn date_keys_answer_with_the_new_date() {
        let mut s = sample();
        let r = with(&mut s, Intent::DateKey { key: "m".into(), field: "edit.date".into() }, &[("edit.date", "12/10/2026")]);
        assert_eq!(r.values.get("edit.date").map(String::as_str), Some("12/1/2026"));
    }

    fn plain_row(s: &crate::controller::Session) -> i64 {
        s.cur().unwrap().txns.iter().rev().find(|t| t.clr.is_empty() && t.split.is_none() && t.link.is_none()).unwrap().id
    }

    #[test]
    fn duplicate_makes_an_uncleared_copy_on_the_same_date_and_opens_it() {
        let mut s = sample();
        let id = s.cur().unwrap().txns.iter().rev().find(|t| t.clr == "R" && t.split.is_none() && t.link.is_none()).unwrap().id;
        let t = s.cur().unwrap().txn(id).unwrap().clone();
        go(&mut s, Intent::Select { id });
        go(&mut s, Intent::Duplicate);
        let e = s.ui.edit.as_ref().expect("the copy opens for editing");
        let copy = s.cur().unwrap().txn(e.id.unwrap()).unwrap();
        assert_ne!(copy.id, id);
        assert_eq!((copy.date.as_str(), copy.payee.as_str(), copy.amt, copy.clr.as_str()), (t.date.as_str(), t.payee.as_str(), t.amt, ""));
        go(&mut s, Intent::Duplicate);
        assert_eq!(s.cur().unwrap().txns.iter().filter(|x| x.payee == t.payee && x.date == t.date).count(), 2, "not while editing");
    }

    #[test]
    fn a_closed_account_refuses_changes_until_reopened() {
        let mut s = sample();
        go(&mut s, Intent::OpenAccount { id: "cu".into() });
        let id = s.cur().unwrap().txns[0].id;
        let n = s.cur().unwrap().txns.len();
        go(&mut s, Intent::Select { id });
        go(&mut s, Intent::Duplicate);
        assert_eq!(s.cur().unwrap().txns.len(), n);
        go(&mut s, Intent::Edit { id: None });
        assert!(s.ui.edit.is_none());
        assert_eq!(s.ui.msg.as_ref().unwrap().text, "This account is closed. Click Reopen account above to make changes.");
        go(&mut s, Intent::Reopen);
        assert!(!s.cur().unwrap().closed);
        assert_eq!(s.ui.msg.as_ref().unwrap().text, "Credit Union Checking is open again.");
        go(&mut s, Intent::Undo);
        assert!(s.cur().unwrap().closed);
    }

    #[test]
    fn editing_a_row_that_is_gone_does_nothing() {
        let mut s = sample();
        go(&mut s, Intent::Edit { id: Some(999_999) });
        assert!(s.ui.edit.is_none());
    }

    #[test]
    fn saving_refuses_each_kind_of_mistake_in_plain_words() {
        let mut s = sample();
        go(&mut s, Intent::Edit { id: None });
        let cases = [
            (vec![("edit.payee", " "), ("edit.out", "5")], "Type who the payee is.", Some("edit.payee")),
            (vec![("edit.payee", "Shop"), ("edit.out", ""), ("edit.in", "five")], "Type the deposit as a number", Some("edit.in")),
            (vec![("edit.out", "5"), ("edit.in", "6")], "Use either Payment or Deposit, not both.", Some("edit.out")),
            (vec![("edit.in", ""), ("edit.cat", "Transfer: Credit Union Checking")], "Credit Union Checking is closed. Reopen it first", Some("edit.cat")),
        ];
        for (fields, msg, field) in cases {
            let r = with(&mut s, Intent::SaveEdit, &fields);
            let e = s.ui.edit.as_ref().expect("still editing");
            assert!(e.error.starts_with(msg), "{}", e.error);
            assert_eq!(r.invalid.as_deref(), field);
        }
    }

    #[test]
    fn split_lines_that_dont_add_up_to_the_amount_are_refused() {
        let mut s = sample();
        go(&mut s, Intent::Edit { id: None });
        with(&mut s, Intent::OpenSplit { id: None }, &[("edit.payee", "Target"), ("edit.out", "30.00")]);
        with(&mut s, Intent::SplitDone, &[("split.0.cat", "Groceries"), ("split.0.amt", "10.00"), ("split.1.cat", "Household"), ("split.1.amt", "20.00")]);
        with(&mut s, Intent::SaveEdit, &[("edit.out", "35.00")]);
        assert_eq!(s.ui.edit.as_ref().unwrap().error, "The split lines add up to 30.00, but the amount is 35.00. Open Split… to fix it.");
    }

    #[test]
    fn a_split_left_with_one_line_becomes_a_plain_category() {
        let mut s = sample();
        go(&mut s, Intent::Edit { id: None });
        with(&mut s, Intent::OpenSplit { id: None }, &[("edit.payee", "Target"), ("edit.out", "30.00")]);
        with(&mut s, Intent::SplitDone, &[("split.0.cat", "Groceries"), ("split.0.amt", "30.00")]);
        let d = &s.ui.edit.as_ref().unwrap().draft;
        assert!(d.split.is_none());
        assert_eq!((d.cat.as_str(), d.out.as_str()), ("Groceries", "30.00"));
    }

    #[test]
    fn the_split_window_removes_lines_but_never_the_last_and_holds_undo() {
        let mut s = sample();
        go(&mut s, Intent::Edit { id: None });
        with(&mut s, Intent::OpenSplit { id: None }, &[("edit.payee", "Target"), ("edit.out", "30.00")]);
        let n = s.ui.split.as_ref().unwrap().lines.len();
        go(&mut s, Intent::SplitRemoveLine { n: 99 });
        assert_eq!(s.ui.split.as_ref().unwrap().lines.len(), n);
        for _ in 0..n {
            go(&mut s, Intent::SplitRemoveLine { n: 0 });
        }
        assert_eq!(s.ui.split.as_ref().unwrap().lines.len(), 1);
        let book = s.book_json();
        go(&mut s, Intent::Undo);
        go(&mut s, Intent::Redo);
        assert!(s.ui.split.is_some());
        assert_eq!(s.book_json(), book);
    }

    #[test]
    fn deleting_a_split_with_two_transfer_lines_says_both_legs_went() {
        let mut s = sample();
        go(&mut s, Intent::Edit { id: None });
        with(&mut s, Intent::OpenSplit { id: None }, &[("edit.payee", "Moving money"), ("edit.out", "300.00")]);
        with(&mut s, Intent::SplitDone, &[("split.0.cat", "Transfer: BofA Savings"), ("split.0.amt", "100.00"),
            ("split.1.cat", "Transfer: BofA Visa"), ("split.1.amt", "200.00")]);
        go(&mut s, Intent::SaveEdit);
        let id = s.ui.sel.unwrap();
        go(&mut s, Intent::Select { id });
        go(&mut s, Intent::Delete);
        assert_eq!(s.ui.msg.as_ref().unwrap().text, "Deleted “Moving money”, 300.00, and its 2 transfers in other accounts.");
    }

    #[test]
    fn mark_reviewed_with_nothing_new_says_so() {
        let mut s = sample();
        for a in &mut s.book.accounts {
            for t in &mut a.txns {
                t.unrev = None;
            }
        }
        let id = plain_row(&s);
        go(&mut s, Intent::Review { id: Some(id) });
        assert_eq!(s.ui.msg.as_ref().unwrap().text, "Everything from the bank has been reviewed.");
    }
}
