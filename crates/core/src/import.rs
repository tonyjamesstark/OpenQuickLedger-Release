//! Bank files (.qfx, .ofx, .csv) brought into an account (ticket 07). As in Quicken for Mac there is no accept step:
//! downloads go straight into the register. One that matches a transaction typed by hand keeps what was typed; the
//! rest are marked New.

use serde_json::Value;

use crate::controller::{Intent, Session, View, EDITING};
use crate::format::{day_name, day_number, esc, m, parse_amount, parse_date, valid};
use crate::forms::{self, Form, FormKind};
use crate::gate::Gate;
use crate::model::{is_xfer, Entered, Filters, Txn};

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub date: String,
    pub amt: i64,
    pub text: String,
    pub num: String,
    pub fitid: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Parsed {
    /// The account number's last four digits, or "".
    pub acct_no: String,
    pub rows: Vec<Row>,
    /// Transactions that couldn't be read.
    pub bad: usize,
    /// "checking", "savings" or "card", when the file says.
    pub ty: Option<&'static str>,
    /// The bank's balance today.
    pub ledger: Option<i64>,
}

pub enum ImportForm {
    Help,
    /// `text` is HTML.
    Error { title: String, text: String },
    Account { parsed: Parsed, file: String },
    Summary { acct: String, file: String, from: String, to: String, items: Vec<String> },
    /// What came in from a Quicken 2017 file after setup; `items` are HTML.
    Quicken { file: String, items: Vec<String> },
}

#[derive(Default)]
struct Merged {
    added: Vec<i64>,
    matched: usize,
    nocat: usize,
    dup: usize,
    /// Payee and next due date of each bill paid.
    bills: Vec<(String, Option<String>)>,
    batch: i64,
}

/* ---------- reading the file ---------- */

fn to_cents(s: &str) -> Option<i64> {
    let s: String = s.chars().filter(|&c| c != '"').collect();
    if s.trim().is_empty() { None } else { parse_amount(&s) }
}

fn payee_key(s: &str) -> String {
    s.to_uppercase().chars().filter(char::is_ascii_uppercase).collect()
}

/// The text after the first `<NAME>` (any case) up to the next tag or line end.
fn tag<'a>(s: &'a str, name: &str) -> &'a str {
    let upper = s.to_ascii_uppercase();
    let Some(at) = upper.find(&format!("<{}>", name.to_ascii_uppercase())) else { return "" };
    let rest = &s[at + name.len() + 2..];
    rest[..rest.find(['<', '\r', '\n']).unwrap_or(rest.len())].trim()
}

pub fn parse_qfx(text: &str) -> Parsed {
    let upper = text.to_ascii_uppercase();
    let mut rows = vec![];
    let mut bad = 0;
    let mut from = 0;
    while let Some(at) = upper[from..].find("<STMTTRN>") {
        let start = from + at + "<STMTTRN>".len();
        let end = ["</STMTTRN>", "<STMTTRN>", "</BANKTRANLIST>"].iter()
            .filter_map(|t| upper[start..].find(t)).min();
        let Some(end) = end else { break };
        let b = &text[start..start + end];
        from = start + end;
        let d = tag(b, "DTPOSTED");
        let date = d.get(..8).filter(|x| x.bytes().all(|c| c.is_ascii_digit()))
            .and_then(|x| valid(x[..4].parse().ok()?, x[4..6].parse().ok()?, x[6..8].parse().ok()?));
        let amt = to_cents(tag(b, "TRNAMT"));
        let words = [tag(b, "NAME"), tag(b, "MEMO")].iter().filter(|x| !x.is_empty()).copied()
            .collect::<Vec<_>>().join(" ").replace("&amp;", "&");
        let fitid = tag(b, "FITID");
        match (date, amt) {
            (Some(date), Some(amt)) if !fitid.is_empty() =>
                rows.push(Row { date, amt, text: words, num: tag(b, "CHECKNUM").into(), fitid: fitid.into() }),
            _ => bad += 1,
        }
    }
    let ledger = upper.find("<LEDGERBAL>").and_then(|l| {
        let bal = l + upper[l..].find("<BALAMT>")? + "<BALAMT>".len();
        let v = &text[bal..];
        to_cents(&v[..v.find(['<', '\r', '\n']).unwrap_or(v.len())])
    });
    let acct_type = tag(text, "ACCTTYPE").to_ascii_uppercase();
    let ty = if upper.contains("<CCACCTFROM>") { "card" }
        else if acct_type == "SAVINGS" || acct_type == "MONEYMRKT" { "savings" } else { "checking" };
    let digits: String = tag(text, "ACCTID").chars().filter(char::is_ascii_digit).collect();
    let acct_no = digits[digits.len().saturating_sub(4)..].to_string();
    Parsed { acct_no, rows, bad, ty: Some(ty), ledger }
}

fn csv_rows(text: &str) -> Vec<Vec<String>> {
    let mut out = vec![];
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let mut cells = vec![];
        let mut cell = String::new();
        let mut quoted = false;
        let mut it = line.chars().peekable();
        while let Some(c) = it.next() {
            match (quoted, c) {
                (true, '"') if it.peek() == Some(&'"') => {
                    cell.push('"');
                    it.next();
                }
                (true, '"') => quoted = false,
                (false, '"') => quoted = true,
                (false, ',') => cells.push(std::mem::take(&mut cell).trim().to_string()),
                _ => cell.push(c),
            }
        }
        cells.push(cell.trim().to_string());
        out.push(cells);
    }
    out
}

/// None when it isn't a bank download (no date, description and amount columns).
pub fn parse_csv(text: &str, today: &str) -> Option<Parsed> {
    let lines = csv_rows(text);
    let is_date = |c: &str| matches!(c.to_lowercase().as_str(), "date" | "posted date");
    let h = lines.iter().position(|r| r.iter().any(|c| is_date(c)) && r.iter().any(|c| c.eq_ignore_ascii_case("amount")))?;
    let col = |f: &dyn Fn(&str) -> bool| lines[h].iter().position(|c| f(&c.to_lowercase()));
    let date_col = col(&|c| c == "date" || c == "posted date")?;
    let text_col = col(&|c| c == "description" || c == "payee")?;
    let amt_col = col(&|c| c == "amount")?;
    let ref_col = col(&|c| c.starts_with("reference"));
    let num_col = col(&|c| c.starts_with("check") || c.starts_with("num"));
    let bal_col = col(&|c| c.starts_with("running bal"));
    let cell = |r: &Vec<String>, i: Option<usize>| i.and_then(|i| r.get(i)).cloned().unwrap_or_default();
    let mut rows = vec![];
    let mut seen = std::collections::HashMap::<String, usize>::new();
    let mut bals: Vec<(String, i64)> = vec![];
    let mut bad = 0;
    for r in &lines[h + 1..] {
        let date = parse_date(&cell(r, Some(date_col)), today);
        if let (Some(d), Some(b)) = (&date, bal_col.and_then(|_| to_cents(&cell(r, bal_col)))) {
            bals.push((d.clone(), b));
        }
        let words = cell(r, Some(text_col));
        let amt_text = cell(r, Some(amt_col));
        if amt_text.is_empty() && words.to_lowercase().starts_with("beginning balance") {
            continue;
        }
        let (Some(date), Some(amt)) = (date, to_cents(&amt_text)) else {
            bad += 1;
            continue;
        };
        let reference = cell(r, ref_col);
        let base = if reference.is_empty() { format!("{date}|{amt}|{words}") } else { reference };
        let n = seen.entry(base.clone()).or_default();
        *n += 1;
        rows.push(Row { date, amt, text: words, num: cell(r, num_col), fitid: format!("csv:{base}#{n}") });
    }
    // The balance today is the running balance on the newest day: the first such row in a newest-first file, the
    // last in an oldest-first one.
    let newest_first = bals.len() > 1 && bals[0].0 > bals[bals.len() - 1].0;
    let latest = bals.iter().map(|b| b.0.as_str()).max().unwrap_or("").to_string();
    let on_latest: Vec<i64> = bals.iter().filter(|b| b.0 == latest).map(|b| b.1).collect();
    let ledger = if newest_first { on_latest.first() } else { on_latest.last() }.copied();
    Some(Parsed { acct_no: String::new(), rows, bad, ty: None, ledger })
}

/* ---------- matching ---------- */

/// A transaction typed by hand that this row from the bank is: same amount, and (with the same check number)
/// within 90 days, else 3 days before to a week after. The nearest wins.
fn find_match(txns: &[Txn], r: &Row) -> Option<usize> {
    let mut best = None;
    let mut gap = i64::MAX;
    for (i, t) in txns.iter().enumerate() {
        if t.fitid.is_some() || t.amt != r.amt {
            continue;
        }
        let d = day_number(&r.date) - day_number(&t.date);
        let ok = if !r.num.is_empty() && t.num == r.num { d.abs() <= 90 } else { (-3..=7).contains(&d) };
        if ok && d.abs() < gap {
            best = Some(i);
            gap = d.abs();
        }
    }
    best
}

/// The bank's description as a payee: one already used that it starts with, else the words before any store
/// number, in title case.
fn clean_payee(s: &Session, text: &str) -> String {
    let k = payee_key(text);
    let mut best = String::new();
    let mut best_len = 0;
    for t in s.book.accounts.iter().flat_map(|a| &a.txns) {
        let pk = payee_key(&t.payee);
        if pk.len() >= 3 && k.starts_with(&pk) && pk.len() > best_len {
            best_len = pk.len();
            best = t.payee.clone();
        }
    }
    if !best.is_empty() {
        return best;
    }
    let c: Vec<char> = text.chars().collect();
    let mut cut = c.len();
    // Cut at the first space followed by a number (an optional # first) that ends the text or a word.
    for i in 0..c.len() {
        if !c[i].is_whitespace() {
            continue;
        }
        let mut j = i;
        while j < c.len() && c[j].is_whitespace() {
            j += 1;
        }
        if j < c.len() && c[j] == '#' {
            j += 1;
        }
        while j < c.len() && c[j].is_whitespace() {
            j += 1;
        }
        if j >= c.len() || !c[j].is_ascii_digit() {
            continue;
        }
        while j < c.len() && (c[j].is_ascii_digit() || matches!(c[j], '-' | '*' | '#')) {
            j += 1;
        }
        if j == c.len() || c[j].is_whitespace() {
            cut = i;
            break;
        }
    }
    let base: Vec<char> = c[..cut].to_vec();
    let base = match base.windows(2).position(|w| w[0].is_whitespace() && w[1].is_whitespace()) {
        Some(p) => &base[..p],
        None => &base[..],
    };
    let base: String = if base.is_empty() { text.to_string() } else { base.iter().collect() };
    let mut out = String::new();
    let mut prev: Option<char> = None;
    for ch in base.to_lowercase().chars() {
        let start = prev.is_none_or(|p| p.is_whitespace() || matches!(p, '&' | '/' | '-'));
        out.push(if start && ch.is_ascii_lowercase() { ch.to_ascii_uppercase() } else { ch });
        prev = Some(ch);
    }
    out
}

/// The category last used for this payee (not a split or a transfer).
fn last_cat(s: &Session, payee: &str) -> String {
    s.book.accounts.iter().flat_map(|a| &a.txns)
        .filter(|t| t.payee == payee && !t.cat.is_empty() && t.split.is_none() && !is_xfer(&t.cat))
        .fold(None::<&Txn>, |f, t| if f.is_none_or(|f| t.date > f.date) { Some(t) } else { f })
        .map(|t| t.cat.clone()).unwrap_or_default()
}

/// A scheduled bill this new transaction pays: same account and amount, the payee it starts with, due within 10 days.
fn bill_for(s: &Session, acct: &str, t: &Txn) -> Option<usize> {
    s.book.reminders.iter().position(|r| r.acct == acct && r.amt == t.amt && r.split.is_none()
        && payee_key(&t.payee).starts_with(&payee_key(&r.payee))
        && (day_number(&t.date) - day_number(&r.next)).abs() <= 10)
}

// A transaction dated up to the day a balance was typed is already in that balance, so the opening absorbs it.
fn merge_rows(s: &mut Session, acct: &str, p: &Parsed) -> Merged {
    s.book.dl_seq += 1;
    let mut res = Merged { batch: s.book.dl_seq, ..Merged::default() };
    let Some(ai) = s.book.accounts.iter().position(|a| a.id == acct) else { return res };
    for r in &p.rows {
        let txns = &mut s.book.accounts[ai].txns;
        if txns.iter().any(|t| t.fitid.as_deref() == Some(&r.fitid)) {
            res.dup += 1;
            continue;
        }
        if let Some(i) = find_match(txns, r) {
            let t = &mut txns[i];
            t.fitid = Some(r.fitid.clone());
            t.bank = Some(r.text.clone());
            t.unrev = Some("matched".into());
            t.dl = Some(res.batch);
            if t.clr.is_empty() {
                t.clr = "c".into();
            }
            res.matched += 1;
            continue;
        }
        let payee = clean_payee(s, &r.text);
        let cat = last_cat(s, &payee);
        let id = s.book.next_id();
        let mut t = Txn { id, date: r.date.clone(), num: r.num.clone(), payee, cat, amt: r.amt, clr: "c".into(),
            hand: false, link: None, memo: String::new(), split: None, unrev: Some("new".into()), dl: Some(res.batch),
            bank: Some(r.text.clone()), fitid: Some(r.fitid.clone()), extra: Default::default() };
        if let Some(ri) = bill_for(s, acct, &t) {
            let rem = s.book.reminders[ri].clone();
            t.payee = rem.payee.clone();
            if t.cat.is_empty() {
                t.cat = rem.cat.clone();
            }
            let eid = s.book.next_id();
            s.book.entered.push(Entered { id: eid, payee: rem.payee.clone(), acct: acct.into(), date: t.date.clone(),
                amt: t.amt, txn_id: t.id, extra: Default::default() });
            let next = crate::bills::advance(&rem.next, &rem.repeat);
            match &next {
                Some(n) => s.book.reminders[ri].next = n.clone(),
                None => {
                    s.book.reminders.remove(ri);
                }
            }
            res.bills.push((rem.payee, next));
        }
        let a = &mut s.book.accounts[ai];
        if a.str_extra("balDate").is_some_and(|d| t.date.as_str() <= d) {
            a.opening = crate::format::total([a.opening, -t.amt]);
        }
        if t.cat.is_empty() {
            res.nocat += 1;
        }
        res.added.push(t.id);
        a.txns.push(t);
    }
    res
}

/* ---------- the steps ---------- */

fn error(s: &mut Session, title: &str, text: String) {
    open(s, ImportForm::Error { title: title.into(), text });
}

pub(crate) fn open(s: &mut Session, k: ImportForm) {
    let mut f = Form::new(FormKind::Import(k));
    if let FormKind::Import(ImportForm::Account { parsed, .. }) = &f.kind {
        let ty = parsed.ty.unwrap_or("checking");
        let name = if parsed.acct_no.is_empty() { String::new() }
            else { format!("{} ending {}", forms::type_of(ty).1, parsed.acct_no) };
        let bal = parsed.ledger.map(|l| m(if forms::is_owed(ty) { -l } else { l })).unwrap_or_default();
        f.vals.insert("type".into(), ty.into());
        f.vals.insert("name".into(), name);
        f.vals.insert("bal".into(), bal);
    }
    let focus = match &f.kind {
        FormKind::Import(ImportForm::Help) => "#form-dlg [data-imp-choose]",
        FormKind::Import(ImportForm::Account { .. }) => "#form-dlg select, #form-dlg input",
        _ => "#form-dlg [type=submit]",
    };
    s.ui.form = Some(f);
    s.focus(focus, false);
}

/// Import file…: a short how-to with a drop area.
pub fn help(s: &mut Session) {
    open(s, ImportForm::Help);
}

pub fn file_chosen(s: &mut Session, i: &Intent) {
    let Intent::FileChosen { name, text, more } = i else { return };
    s.ui.form = None;
    if s.ui.gate.is_none() && s.ui.edit.is_some() {
        return s.say_plain(&format!("{EDITING} Then drop the file again."));
    }
    if *more {
        return error(s, "One file at a time", "Drop or choose one bank file, then the next one after it is done.".into());
    }
    import_file(s, name, text);
}

fn import_file(s: &mut Session, file: &str, text: &str) {
    let name = format!("“{}”", esc(file));
    let p = if text.to_ascii_uppercase().contains("<OFX>") { Some(parse_qfx(text)) } else { parse_csv(text, &s.today) };
    let Some(p) = p else {
        return if file.to_lowercase().ends_with(".csv") {
            error(s, "Can’t read this spreadsheet", format!("{name} doesn’t have the columns a bank download has (a date, a description and an amount). Download it from the bank’s website again, as a spreadsheet (.csv) or a Quicken file (.qfx)."))
        } else {
            error(s, "Can’t import this file", format!("{name} isn’t a bank download OpenQuickLedger can read. On the bank’s website, download the transactions as a Quicken file (.qfx) or a spreadsheet (.csv), then import that."))
        };
    };
    if p.rows.is_empty() {
        return error(s, "No transactions in this file", if p.bad > 0 {
            format!("None of the transactions in {name} could be read. Download it from the bank’s website again; if it happens again, the file may be damaged.")
        } else {
            format!("{name} has no transactions in it. Check the dates you picked on the bank’s website, then download it again.")
        });
    }
    let known = (!p.acct_no.is_empty()).then(|| s.book.accounts.iter().find(|a| a.acct_no.as_deref() == Some(&p.acct_no))).flatten();
    if let Some(a) = known {
        if a.closed {
            return error(s, "This account is closed", format!("{name} is for {}, which is closed. Open its register, choose Reopen account, then import again.", esc(&a.name)));
        }
        let id = a.id.clone();
        return import_into(s, &id, p, file);
    }
    let chosen = {
        let choices = choices(s);
        let cur = s.cur().filter(|a| choices.iter().any(|c| c.0 == a.id));
        // From a register, the file most likely belongs to it, unless the file and the account name different
        // account numbers; during setup, most likely to an account not added yet.
        let in_register = s.ui.gate.is_none() && s.ui.view == View::Account
            && cur.is_some_and(|a| p.acct_no.is_empty() || a.acct_no.is_none());
        if in_register { cur.unwrap().id.clone() }
        else if !p.acct_no.is_empty() || s.ui.gate.is_some() || choices.is_empty() { "new".into() }
        else { choices[0].0.clone() }
    };
    open(s, ImportForm::Account { parsed: p, file: file.into() });
    if let Some(f) = &mut s.ui.form {
        f.vals.insert("acct".into(), chosen);
    }
}

/// Open, shown bank and card accounts: (id, name).
fn choices(s: &Session) -> Vec<(String, String)> {
    s.book.accounts.iter().filter(|a| !a.closed && !a.hidden && matches!(a.kind.as_str(), "bank" | "card"))
        .map(|a| (a.id.clone(), a.name.clone())).collect()
}

fn import_into(s: &mut Session, acct: &str, p: Parsed, file: &str) {
    s.push_undo(&format!("importing “{file}”"));
    let res = merge_rows(s, acct, &p);
    finish(s, acct, p, file, res);
}

fn finish(s: &mut Session, acct: &str, p: Parsed, file: &str, res: Merged) {
    let Some(ai) = s.book.accounts.iter().position(|a| a.id == acct) else { return };
    let name = s.book.accounts[ai].name.clone();
    if res.added.is_empty() && res.matched == 0 {
        s.drop_undo();
        let unread = if p.bad > 0 {
            format!(" {} other {} left out.", p.bad,
                if p.bad == 1 { "line couldn’t be read and was" } else { "lines couldn’t be read and were" })
        } else {
            String::new()
        };
        return error(s, "Nothing new in this file", format!("All {} transactions in “{}” are already in {}.{unread} If you expected new ones, download a later range of dates from the bank.",
            p.rows.len(), esc(file), esc(&name)));
    }
    let a = &mut s.book.accounts[ai];
    if !p.acct_no.is_empty() {
        a.acct_no = Some(p.acct_no.clone());
    }
    a.sort_txns();
    a.extra.insert("lastDl".into(), Value::from(res.batch));
    a.extra.insert("lastImport".into(), Value::from(s.today.clone()));
    s.ui.view = View::Account;
    s.ui.id = Some(acct.into());
    s.ui.sel = None;
    s.ui.edit = None;
    s.ui.msg = None;
    s.ui.filters = Filters::default();
    if matches!(s.ui.gate, Some(Gate::Setup { .. })) {
        let n = res.added.len() + res.matched;
        return crate::gate::imported(s, &format!("Brought in {n} transaction{} from “{file}” into {name}. Add the next file, or Continue.",
            if n == 1 { "" } else { "s" }));
    }
    let n = |x: usize, one: &str, many: &str| format!("<b>{x}</b> {}", if x == 1 { one } else { many });
    let mut items = vec![];
    if !res.added.is_empty() {
        let cats = match res.nocat {
            0 => "Categories come from the last time you paid each payee.".to_string(),
            1 => "One has no category yet.".into(),
            k => format!("{k} have no category yet."),
        };
        items.push(format!("{}, marked <span class=\"dl new\">New</span>. {cats}", n(res.added.len(), "new transaction", "new transactions")));
    }
    if res.matched > 0 {
        items.push(format!("{}, marked <span class=\"dl matched\" role=\"img\" aria-label=\"a blue ring\"></span>. What you typed is kept.",
            n(res.matched, "matched one you had typed in", "matched ones you had typed in")));
    }
    for (payee, next) in &res.bills {
        let due = next.as_ref().map(|d| format!(" Next due {}.", day_name(d, &s.today))).unwrap_or_default();
        items.push(format!("Paid the <b>{}</b> bill you had scheduled.{due}", esc(payee)));
    }
    if res.dup > 0 {
        items.push(format!("{}.", n(res.dup, "was already here and was left out", "were already here and were left out")));
    }
    if p.bad > 0 {
        items.push(format!("{}.", n(p.bad, "line in the file couldn’t be read and was left out", "lines in the file couldn’t be read and were left out")));
    }
    let from = p.rows.iter().map(|r| r.date.as_str()).min().unwrap_or("").to_string();
    let to = p.rows.iter().map(|r| r.date.as_str()).max().unwrap_or("").to_string();
    open(s, ImportForm::Summary { acct: name, file: file.into(), from, to, items });
}

/// The import form's actions. True when it took the intent.
pub fn handle(s: &mut Session, i: &Intent) -> bool {
    let Some(Form { kind: FormKind::Import(k), .. }) = &s.ui.form else { return false };
    match (i, k) {
        (Intent::Menu { id }, ImportForm::Help) if id == "import" => s.reply().pick_file = true,
        (Intent::Undo, ImportForm::Summary { .. } | ImportForm::Quicken { .. }) => {
            s.ui.form = None;
            s.step(true);
        }
        (Intent::FileChosen { .. }, _) => file_chosen(s, i),
        _ => return false,
    }
    true
}

pub fn submit(s: &mut Session, f: Form) {
    let FormKind::Import(k) = f.kind else { return };
    match k {
        ImportForm::Help | ImportForm::Error { .. } | ImportForm::Quicken { .. } => s.focus_row(),
        ImportForm::Summary { .. } => crate::register::show_downloads(s, "lastdl"),
        ImportForm::Account { parsed, file } => {
            let acct = f.vals.get("acct").cloned().unwrap_or_else(|| "new".into());
            if acct != "new" {
                return import_into(s, &acct, parsed, &file);
            }
            let form = Form { kind: FormKind::NewAccount { for_setup: false }, vals: f.vals.clone(), err: String::new() };
            match forms::read_account(s, &form) {
                Err((msg, field)) => {
                    s.ui.form = Some(Form { kind: FormKind::Import(ImportForm::Account { parsed, file }), ..f });
                    forms::fail(s, &msg, field);
                }
                Ok((name, ty, bal)) => {
                    s.push_undo(&format!("importing “{file}”"));
                    let acct_no = (!parsed.acct_no.is_empty()).then(|| parsed.acct_no.clone());
                    let id = forms::create_account(s, &name, &ty, bal, acct_no.clone());
                    if let (Some(no), Some(a)) = (acct_no, s.book.acct_mut(&id)) {
                        a.note = format!("account ending {no}");
                    }
                    let res = merge_rows(s, &id, &parsed);
                    finish(s, &id, parsed, &file, res);
                }
            }
        }
    }
}

/* ---------- view ---------- */

/// (header, body, footer) of the import form.
pub fn render(s: &Session, f: &Form, k: &ImportForm) -> (String, String, String) {
    let cancel = |words: &str| format!("<button type=\"button\" class=\"btn\" data-form-cancel{}>{words}</button>",
        forms::on(&Intent::FormCancel));
    let ok = |words: &str| format!("<button type=\"submit\" class=\"btn primary\"{}>{words}</button>", forms::on(&Intent::FormSubmit));
    match k {
        ImportForm::Help => ("<h2 id=\"form-title\">Import a bank file</h2>\
            <p>Brings in transactions downloaded from your bank’s website. Ones you already typed in are matched, not doubled.</p>".into(),
            format!("<div class=\"dropzone\"><span>Drag the file here, or</span>\
            <button type=\"button\" class=\"btn primary\" data-imp-choose{}>Choose file…</button></div>\
            <p class=\"form-note pad\">At Bank of America: open the account, choose <b>Download</b>, pick the dates, and save it as a \
            <b>Quicken</b> file (.qfx) or a <b>spreadsheet</b> (.csv). It goes to your Downloads folder.</p>",
                forms::on(&Intent::Menu { id: "import".into() })),
            format!("<span class=\"end\"></span>{}", cancel("Cancel"))),
        ImportForm::Error { title, text } => (format!("<h2 id=\"form-title\">{}</h2><p>{text}</p>", esc(title)), String::new(),
            format!("<span class=\"end\"></span>{}", ok("OK"))),
        ImportForm::Summary { acct, file, from, to, items } => (
            format!("<h2 id=\"form-title\">Imported into {}</h2><p>From “{}”, {} to {}.</p>", esc(acct), esc(file),
                day_name(from, &s.today), day_name(to, &s.today)),
            format!("<ul class=\"imp-sum\">{}</ul>", items.iter().map(|x| format!("<li>{x}</li>")).collect::<String>()),
            format!("<button type=\"button\" class=\"btn\" data-imp-undo{}>Undo import</button><span class=\"end\"></span>{}{}",
                forms::on(&Intent::Undo), cancel("Close"), ok("Show what came in"))),
        ImportForm::Quicken { file, items } => (
            format!("<h2 id=\"form-title\">Brought in from Quicken</h2><p>From “{}”. Your Quicken file isn’t changed.</p>", esc(file)),
            format!("<ul class=\"imp-sum\">{}</ul>", items.iter().map(|x| format!("<li>{x}</li>")).collect::<String>()),
            format!("<button type=\"button\" class=\"btn\" data-imp-undo{}>Undo</button><span class=\"end\"></span>{}",
                forms::on(&Intent::Undo), ok("Close"))),
        ImportForm::Account { parsed: p, file } => {
            let name = format!("“{}”", esc(file));
            let choices = choices(s);
            let chosen = f.val("acct");
            let opt = |v: &str, words: &str| format!("<option value=\"{}\"{}>{}</option>", esc(v),
                if v == chosen { " selected" } else { "" }, esc(words));
            let opts: String = choices.iter().map(|(id, n)| opt(id, n)).collect::<String>() + &opt("new", "A new account…");
            let pick = if choices.is_empty() { "<input type=\"hidden\" name=\"form.acct\" value=\"new\">".to_string() }
                else { format!("<label for=\"f-acct\">Account</label>{}", forms::select_box("acct", &opts, &forms::changed())) };
            let n = p.rows.len();
            (format!("<h2 id=\"form-title\">{}</h2><p>{}</p>",
                if choices.is_empty() { "Set up the account for this file" } else { "Which account is this file for?" },
                if p.acct_no.is_empty() { format!("{name} doesn’t say which account it came from.") }
                    else { format!("{name} is for an account ending in {}.", p.acct_no) }),
             format!("<div class=\"form-grid\">{pick}<div class=\"form-sub\" data-new-fields{}>{}</div></div>{}",
                if chosen == "new" { "" } else { " hidden" }, forms::account_fields(f, true),
                if p.acct_no.is_empty() { "" } else { "<p class=\"form-note pad\">OpenQuickLedger will remember this next time.</p>" }),
             format!("<span class=\"end\"></span>{}{}", cancel("Cancel"),
                ok(&format!("Import {n} transaction{}", if n == 1 { "" } else { "s" }))))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controller::tests::{go, sample, with};

    const QFX: &str = include_str!("../../../ui/checks/fixtures/bofa-checking.qfx");

    fn choose(s: &mut Session, name: &str, text: &str) {
        go(s, Intent::FileChosen { name: name.into(), text: text.into(), more: false });
    }

    fn title(s: &Session) -> String {
        let Some(Form { kind: FormKind::Import(k), .. }) = &s.ui.form else { return String::new() };
        match k {
            ImportForm::Help => "help".into(),
            ImportForm::Error { title, .. } => title.clone(),
            ImportForm::Account { .. } => "account".into(),
            ImportForm::Summary { acct, items, .. } => format!("{acct}: {}", items.join(" | ")),
            ImportForm::Quicken { items, .. } => format!("quicken: {}", items.join(" | ")),
        }
    }

    #[test]
    fn qfx_odd_dates_are_counted_not_fatal() {
        for d in ["2026120é", "é2026120", "2026-12-01", "20261", "20261340", "", "２０２６１２０１"] {
            let text = QFX.replacen("<DTPOSTED>", &format!("<DTPOSTED>{d}<X>"), 1);
            let p = parse_qfx(&text);
            assert_eq!((p.rows.len(), p.bad), (12, 1), "{d}");
        }
        let mut s = sample();
        choose(&mut s, "odd.qfx", &QFX.replacen("<DTPOSTED>", "<DTPOSTED>2026120é", 1));
        assert!(title(&s).contains("1</b> line in the file couldn’t be read"), "{}", title(&s));
    }

    #[test]
    fn qfx_parses() {
        let p = parse_qfx(QFX);
        assert_eq!(p.acct_no, "4821");
        assert_eq!(p.rows.len(), 13);
        assert_eq!(p.ty, Some("checking"));
    }

    #[test]
    fn csv_balance_is_the_newest_rows_either_way() {
        for t in ["Date,Description,Amount,Running Bal.\n12/09/2026,B,-10.00,90.00\n12/01/2026,A,-5.00,100.00\n",
            "Date,Description,Amount,Running Bal.\n12/01/2026,A,-5.00,100.00\n12/09/2026,B,-10.00,90.00\n"] {
            assert_eq!(parse_csv(t, "2026-12-10").unwrap().ledger, Some(9000));
        }
    }

    #[test]
    fn payees_are_cleaned() {
        let s = sample();
        assert_eq!(clean_payee(&s, "WALGREENS #1234 SPRINGFIELD IL"), "Walgreens");
        assert_eq!(clean_payee(&s, "SHELL OIL 57444  SPRINGFIELD"), "Shell Oil");
        assert_eq!(clean_payee(&s, "B&H PHOTO"), "B&H Photo");
    }

    #[test]
    fn import_matches_and_is_not_doubled() {
        let mut s = sample();
        go(&mut s, Intent::OpenAccount { id: "chk".into() });
        let before = s.cur().unwrap().txns.len();
        choose(&mut s, "bofa-checking.qfx", QFX);
        let t = title(&s);
        assert!(t.starts_with("BofA Checking: <b>3</b> new transactions"), "{t}");
        assert!(t.contains("<b>10</b> matched ones") && t.contains("Paid the <b>City Water</b> bill"), "{t}");
        assert_eq!(s.cur().unwrap().txns.len(), before + 3);
        go(&mut s, Intent::FormCancel);
        choose(&mut s, "bofa-checking.qfx", QFX);
        assert_eq!(title(&s), "Nothing new in this file");
        assert_eq!(s.cur().unwrap().txns.len(), before + 3);
    }

    #[test]
    fn unknown_number_asks_and_new_account_is_made() {
        let mut s = sample();
        let text = "<OFX><BANKACCTFROM><ACCTID>99990001<ACCTTYPE>SAVINGS</BANKACCTFROM><STMTTRN><DTPOSTED>20261201<TRNAMT>-5.00<FITID>x1<NAME>FEE</STMTTRN></OFX>";
        choose(&mut s, "new.qfx", text);
        assert_eq!(title(&s), "account");
        assert_eq!(s.ui.form.as_ref().unwrap().val("name"), "Savings ending 0001");
        with(&mut s, Intent::FormSubmit, &[("form.acct", "new"), ("form.name", "Savings ending 0001")]);
        assert!(title(&s).starts_with("Savings ending 0001: <b>1</b> new transaction,"), "{}", title(&s));
        let a = s.book.acct_by_name("Savings ending 0001").unwrap();
        assert_eq!((a.acct_no.as_deref(), a.txns.len(), a.sub.as_deref()), (Some("0001"), 1, Some("savings")));
        go(&mut s, Intent::Undo);
        assert!(s.ui.form.is_none() && s.book.acct_by_name("Savings ending 0001").is_none());
    }

    #[test]
    fn plain_words_when_wrong() {
        let mut s = sample();
        choose(&mut s, "x.pdf", "%PDF-1.4");
        assert_eq!(title(&s), "Can’t import this file");
        choose(&mut s, "x.csv", "Dear customer,\nhello");
        assert_eq!(title(&s), "Can’t read this spreadsheet");
        go(&mut s, Intent::FileChosen { name: "a".into(), text: "".into(), more: true });
        assert_eq!(title(&s), "One file at a time");
    }

    #[test]
    fn csv_quotes_blank_lines_and_the_beginning_balance_row_are_read_as_a_bank_means_them() {
        let t = "Date,Description,Amount,Running Bal.\n\n12/01/2026,Beginning balance as of 12/01/2026,,100.00\n\
            12/02/2026,\"JOE'S \"\"BEST\"\" PIZZA, MAIN ST\",-5.00,95.00\n";
        let p = parse_csv(t, "2026-12-10").unwrap();
        assert_eq!(p.rows.len(), 1);
        assert_eq!((p.rows[0].text.as_str(), p.rows[0].amt), ("JOE'S \"BEST\" PIZZA, MAIN ST", -500));
    }

    #[test]
    fn a_store_number_after_a_spaced_hash_is_cut_from_the_payee() {
        let s = sample();
        assert_eq!(clean_payee(&s, "ACE HARDWARE #  0457 SPRINGFIELD"), "Ace Hardware");
    }

    #[test]
    fn a_download_that_pays_a_one_time_bill_takes_its_payee_and_category_and_ends_it() {
        let mut s = sample();
        let rid = s.book.next_id();
        s.book.reminders.push(crate::model::Reminder { id: rid, payee: "Dr. Okafor".into(), amt: -12000, acct: "chk".into(),
            cat: "Medical".into(), repeat: "once".into(), next: "2026-12-08".into(), split: None, extra: Default::default() });
        let p = Parsed { acct_no: String::new(), ty: None, ledger: None, bad: 0,
            rows: vec![Row { date: "2026-12-09".into(), amt: -12000, text: "DR OKAFOR CLINIC".into(), num: String::new(), fitid: "X1".into() }] };
        let res = merge_rows(&mut s, "chk", &p);
        assert_eq!(res.bills, [("Dr. Okafor".to_string(), None)]);
        assert!(s.book.reminders.iter().all(|r| r.id != rid));
        let t = s.book.acct("chk").unwrap().txns.iter().find(|t| t.fitid.as_deref() == Some("X1")).unwrap();
        assert_eq!((t.payee.as_str(), t.cat.as_str()), ("Dr. Okafor", "Medical"));
    }

    #[test]
    fn a_file_dropped_while_editing_waits_and_unreadable_rows_are_named() {
        let mut s = sample();
        go(&mut s, Intent::Edit { id: None });
        choose(&mut s, "bofa-checking.qfx", QFX);
        assert!(s.ui.msg.as_ref().unwrap().text.ends_with("Then drop the file again."));
        assert_eq!(title(&s), "");
        go(&mut s, Intent::CancelEdit);
        choose(&mut s, "bank.csv", "Date,Description,Amount\nyesterday,Coffee,-3.00\n");
        assert_eq!(title(&s), "No transactions in this file");
        let Some(Form { kind: FormKind::Import(ImportForm::Error { text, .. }), .. }) = &s.ui.form else { panic!() };
        assert!(text.starts_with("None of the transactions in “bank.csv” could be read."), "{text}");
    }

    #[test]
    fn the_summary_counts_what_has_no_category() {
        let mut s = sample();
        go(&mut s, Intent::OpenAccount { id: "chk".into() });
        choose(&mut s, "bank.csv", "Date,Description,Amount\n12/09/2026,ZQXV UNKNOWN 1,-3.00\n12/09/2026,QQQZ UNKNOWN 2,-4.00\n");
        assert_eq!(title(&s), "account", "a spreadsheet has no account number, so it asks which account");
        with(&mut s, Intent::FormSubmit, &[("form.acct", "chk")]);
        let t = title(&s);
        assert!(t.contains("2 have no category yet."), "{t}");
        go(&mut s, Intent::Undo);
        choose(&mut s, "bank.csv", "Date,Description,Amount\n12/09/2026,ZQXV UNKNOWN 1,-3.00\n");
        with(&mut s, Intent::FormSubmit, &[("form.acct", "chk")]);
        assert!(title(&s).contains("One has no category yet."), "{}", title(&s));
    }
}
