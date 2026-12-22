//! Bank files (.qfx, .ofx, .csv) brought into an account (ticket 07). As in Quicken for Mac there is no accept step:
//! downloads go straight into the register. One that matches a transaction typed by hand keeps what was typed; the
//! rest are marked New.

use serde_json::Value;

use crate::controller::{Intent, Session, View, EDITING};
use crate::format::{day_name, day_number, esc, m, parse_amount, parse_date, valid};
use crate::forms::{self, Form, FormKind};
use crate::gate::Gate;
use crate::model::{is_xfer, Clr, Txn};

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
    Error {
        title: String,
        text: String,
    },
    Account {
        parsed: Parsed,
        file: String,
    },
    Summary {
        acct: String,
        file: String,
        from: String,
        to: String,
        items: Vec<String>,
    },
    /// What came in from a Quicken 2017 file after setup, in plain words.
    /// `undo` is false when nothing changed, so there is nothing to undo.
    Quicken {
        file: String,
        items: Vec<String>,
        undo: bool,
    },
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
    if s.trim().is_empty() {
        None
    } else {
        parse_amount(&s)
    }
}

/// An amount as a QFX file writes it: "+12.00", "-12.000" (extra zeros) or "-12,50" (comma for the point).
fn qfx_cents(s: &str) -> Option<i64> {
    let s = s.trim();
    let s = s.strip_prefix('+').unwrap_or(s);
    let s = match s.split_once(',') {
        Some((w, f)) if !s.contains('.') && !f.contains(',') && (1..=2).contains(&f.len()) => format!("{w}.{f}"),
        _ => s.to_string(),
    };
    let s = match s.split_once('.') {
        Some((w, f)) if f.len() > 2 && f[2..].bytes().all(|c| c == b'0') => format!("{w}.{}", &f[..2]),
        _ => s,
    };
    to_cents(&s)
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
        let end = ["</STMTTRN>", "<STMTTRN>", "</BANKTRANLIST>"].iter().filter_map(|t| upper[start..].find(t)).min();
        let Some(end) = end else { break };
        let b = &text[start..start + end];
        from = start + end;
        let d = tag(b, "DTPOSTED");
        let date = d
            .get(..8)
            .filter(|x| x.bytes().all(|c| c.is_ascii_digit()))
            .and_then(|x| valid(x[..4].parse().ok()?, x[4..6].parse().ok()?, x[6..8].parse().ok()?));
        let amt = qfx_cents(tag(b, "TRNAMT"));
        let words = [tag(b, "NAME"), tag(b, "MEMO")]
            .iter()
            .filter(|x| !x.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(" ")
            .replace("&amp;", "&");
        let fitid = tag(b, "FITID");
        match (date, amt) {
            (Some(date), Some(amt)) if !fitid.is_empty() => {
                rows.push(Row { date, amt, text: words, num: tag(b, "CHECKNUM").into(), fitid: fitid.into() })
            }
            _ => bad += 1,
        }
    }
    let ledger = upper.find("<LEDGERBAL>").and_then(|l| {
        let bal = l + upper[l..].find("<BALAMT>")? + "<BALAMT>".len();
        let v = &text[bal..];
        qfx_cents(&v[..v.find(['<', '\r', '\n']).unwrap_or(v.len())])
    });
    let acct_type = tag(text, "ACCTTYPE").to_ascii_uppercase();
    let ty = if upper.contains("<CCACCTFROM>") {
        "card"
    } else if acct_type == "SAVINGS" || acct_type == "MONEYMRKT" {
        "savings"
    } else {
        "checking"
    };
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
    let h = lines
        .iter()
        .position(|r| r.iter().any(|c| is_date(c)) && r.iter().any(|c| c.eq_ignore_ascii_case("amount")))?;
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
    s.book
        .accounts
        .iter()
        .flat_map(|a| &a.txns)
        .filter(|t| t.payee == payee && !t.cat.is_empty() && t.split.is_none() && !is_xfer(&t.cat))
        .fold(None::<&Txn>, |f, t| if f.is_none_or(|f| t.date > f.date) { Some(t) } else { f })
        .map(|t| t.cat.clone())
        .unwrap_or_default()
}

/// A scheduled bill this new transaction pays: same account and amount, the payee it starts with, due within 10 days.
fn bill_for(s: &Session, acct: &str, t: &Txn) -> Option<usize> {
    s.book.reminders.iter().position(|r| {
        r.acct == acct
            && r.amt == t.amt
            && r.split.is_none()
            && !payee_key(&r.payee).is_empty()
            && payee_key(&t.payee).starts_with(&payee_key(&r.payee))
            && (day_number(&t.date) - day_number(&r.next)).abs() <= 10
    })
}

// A transaction dated up to the day a balance was typed is already in that balance, so the opening absorbs it.
fn merge_rows(s: &mut Session, acct: &str, p: &Parsed) -> Merged {
    s.book.dl_seq += 1;
    let mut res = Merged { batch: s.book.dl_seq, ..Merged::default() };
    let Some(ai) = s.book.accounts.iter().position(|a| a.id == acct) else { return res };
    let mut claimed = vec![];
    for r in &p.rows {
        let txns = &mut s.book.accounts[ai].txns;
        if txns.iter().any(|t| t.fitid.as_deref() == Some(&r.fitid)) {
            res.dup += 1;
            continue;
        }
        // The bank changed its ids: the same date, amount and wording as one downloaded before is that one. Each
        // earlier one stands for a single row, and none from this file does, so twins in one file both come in.
        let again = txns.iter().find(|t| {
            t.fitid.is_some()
                && t.dl != Some(res.batch)
                && t.date == r.date
                && t.amt == r.amt
                && t.bank.as_deref() == Some(&r.text)
                && !claimed.contains(&t.id)
        });
        if let Some(t) = again {
            claimed.push(t.id);
            res.dup += 1;
            continue;
        }
        if let Some(i) = find_match(txns, r) {
            let t = &mut txns[i];
            t.fitid = Some(r.fitid.clone());
            t.bank = Some(r.text.clone());
            t.unrev = Some("matched".into());
            t.dl = Some(res.batch);
            if t.clr == Clr::No {
                t.clr = Clr::Cleared;
            }
            res.matched += 1;
            continue;
        }
        let payee = clean_payee(s, &r.text);
        let cat = last_cat(s, &payee);
        let id = s.book.next_id();
        let mut t = Txn {
            id,
            date: r.date.clone(),
            num: r.num.clone(),
            payee,
            cat,
            amt: r.amt,
            clr: Clr::Cleared,
            unrev: Some("new".into()),
            dl: Some(res.batch),
            bank: Some(r.text.clone()),
            fitid: Some(r.fitid.clone()),
            ..Txn::default()
        };
        if let Some(ri) = bill_for(s, acct, &t) {
            let rem = s.book.reminders[ri].clone();
            t.payee = rem.payee.clone();
            if t.cat.is_empty() && s.book.xfer_problem(&rem.cat, acct).is_none() {
                t.cat = rem.cat.clone();
            }
            let (_, next) = s.book.pay_reminder(rem.id, acct, &t);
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
        s.book.put_txn(ai, t);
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
        let name = if parsed.acct_no.is_empty() {
            String::new()
        } else {
            format!("{} ending {}", forms::type_of(ty).label, parsed.acct_no)
        };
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
        return error(
            s,
            "One file at a time",
            "Drop or choose one bank file, then the next one after it is done.".into(),
        );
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
        return error(
            s,
            "No transactions in this file",
            if p.bad > 0 {
                format!("None of the transactions in {name} could be read. Download it from the bank’s website again; if it happens again, the file may be damaged.")
            } else {
                format!("{name} has no transactions in it. Check the dates you picked on the bank’s website, then download it again.")
            },
        );
    }
    let known = (!p.acct_no.is_empty())
        .then(|| s.book.accounts.iter().find(|a| a.acct_no.as_deref() == Some(&p.acct_no)))
        .flatten();
    if let Some(a) = known {
        if a.closed {
            return error(
                s,
                "This account is closed",
                format!(
                    "{name} is for {}, which is closed. Open its register, choose Reopen account, then import again.",
                    esc(&a.name)
                ),
            );
        }
        let id = a.id.clone();
        return import_into(s, &id, p, file);
    }
    let chosen = {
        let choices = choices(s);
        let cur = s.cur().filter(|a| choices.iter().any(|c| c.0 == a.id));
        // From a register, the file most likely belongs to it, unless the file and the account name different
        // account numbers; during setup, most likely to an account not added yet.
        let in_register = s.ui.gate.is_none()
            && s.ui.view == View::Account
            && cur.is_some_and(|a| p.acct_no.is_empty() || a.acct_no.is_none());
        if in_register {
            cur.unwrap().id.clone()
        } else if !p.acct_no.is_empty() || s.ui.gate.is_some() || choices.is_empty() {
            "new".into()
        } else {
            choices[0].0.clone()
        }
    };
    open(s, ImportForm::Account { parsed: p, file: file.into() });
    if let Some(f) = &mut s.ui.form {
        f.vals.insert("acct".into(), chosen);
    }
}

/// Open, shown bank and card accounts: (id, name).
fn choices(s: &Session) -> Vec<(String, String)> {
    s.book
        .accounts
        .iter()
        .filter(|a| !a.closed && !a.hidden && matches!(a.kind.as_str(), "bank" | "card"))
        .map(|a| (a.id.clone(), a.name.clone()))
        .collect()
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
            format!(
                " {} other {} left out.",
                p.bad,
                if p.bad == 1 { "line couldn’t be read and was" } else { "lines couldn’t be read and were" }
            )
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
    a.extra.insert("lastDl".into(), Value::from(res.batch));
    a.extra.insert("lastImport".into(), Value::from(s.today.clone()));
    s.open_account(Some(acct));
    if matches!(s.ui.gate, Some(Gate::Setup { .. })) {
        let n = res.added.len() + res.matched;
        return crate::gate::imported(
            s,
            &format!(
                "Brought in {n} transaction{} from “{file}” into {name}. Add the next file, or Continue.",
                if n == 1 { "" } else { "s" }
            ),
        );
    }
    let n = |x: usize, one: &str, many: &str| format!("<b>{x}</b> {}", if x == 1 { one } else { many });
    let mut items = vec![];
    if !res.added.is_empty() {
        let cats = match res.nocat {
            0 => "Categories come from the last time you paid each payee.".to_string(),
            1 => "One has no category yet.".into(),
            k => format!("{k} have no category yet."),
        };
        items.push(format!(
            "{}, marked <span class=\"dl new\">New</span>. {cats}",
            n(res.added.len(), "new transaction", "new transactions")
        ));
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
        items.push(format!(
            "{}.",
            n(res.dup, "was already here and was left out", "were already here and were left out")
        ));
    }
    if p.bad > 0 {
        items.push(format!(
            "{}.",
            n(
                p.bad,
                "line in the file couldn’t be read and was left out",
                "lines in the file couldn’t be read and were left out"
            )
        ));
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
        (Intent::Undo, ImportForm::Quicken { undo: false, .. }) => s.ui.form = None,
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
            let form =
                Form { kind: FormKind::NewAccount { for_setup: false }, vals: f.vals.clone(), err: String::new() };
            match forms::read_account(s, &form) {
                Err((msg, field)) => {
                    let f = Form { kind: FormKind::Import(ImportForm::Account { parsed, file }), ..f };
                    forms::refuse(s, f, &msg, field);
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
    let cancel = |words: &str| {
        format!(
            "<button type=\"button\" class=\"btn\" data-form-cancel{}>{words}</button>",
            forms::on(&Intent::FormCancel)
        )
    };
    let ok = |words: &str| {
        format!("<button type=\"submit\" class=\"btn primary\"{}>{words}</button>", forms::on(&Intent::FormSubmit))
    };
    match k {
        ImportForm::Help => ("<h2 id=\"form-title\">Import a bank file</h2>\
            <p>Brings in transactions downloaded from your bank’s website. Ones you already typed in are matched, not doubled.</p>".into(),
            format!("<div class=\"dropzone\"><span>Drag the file here, or</span>\
            <button type=\"button\" class=\"btn primary\" data-imp-choose{}>Choose file…</button></div>\
            <p class=\"form-note pad\">On your bank’s website: open the account, choose <b>Download</b> (some banks say <b>Export</b>), pick the dates, and save it as a \
            <b>Quicken</b> file (.qfx) or a <b>spreadsheet</b> (.csv). It goes to your Downloads folder.</p>",
                forms::on(&Intent::Menu { id: crate::menu::MenuId::Import.id() })),
            format!("<span class=\"end\"></span>{}", cancel("Cancel"))),
        ImportForm::Error { title, text } => (format!("<h2 id=\"form-title\">{}</h2><p>{text}</p>", esc(title)), String::new(),
            format!("<span class=\"end\"></span>{}", ok("OK"))),
        ImportForm::Summary { acct, file, from, to, items } => (
            format!("<h2 id=\"form-title\">Imported into {}</h2><p>From “{}”, {} to {}.</p>", esc(acct), esc(file),
                day_name(from, &s.today), day_name(to, &s.today)),
            format!("<ul class=\"imp-sum\">{}</ul>", items.iter().map(|x| format!("<li>{x}</li>")).collect::<String>()),
            format!("<button type=\"button\" class=\"btn\" data-imp-undo{}>Undo import</button><span class=\"end\"></span>{}{}",
                forms::on(&Intent::Undo), cancel("Close"), ok("Show what came in"))),
        ImportForm::Quicken { file, items, undo } => (
            format!("<h2 id=\"form-title\">Brought in from Quicken</h2><p>From “{}”. Your Quicken file isn’t changed.</p>", esc(file)),
            format!("<ul class=\"imp-sum\">{}</ul>", items.iter().map(|x| format!("<li>{}</li>", esc(x))).collect::<String>()),
            format!("{}<span class=\"end\"></span>{}", if *undo {
                format!("<button type=\"button\" class=\"btn\" data-imp-undo{}>Undo</button>", forms::on(&Intent::Undo))
            } else { String::new() }, ok("Close"))),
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
mod tests;
