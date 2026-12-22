//! Making a book from a Quicken file: its accounts, transactions with their transfer links, categories and
//! repeating bills, and notes on what couldn't come in as Quicken has it.

use std::collections::{BTreeSet, HashMap};

use qmac_reader::{Kind, Quicken, Status};
use serde_json::Map;

use super::{count, few, free_name, pick, qid};
use crate::format::{is_iso, mdy};
use crate::model::{is_xfer, Account, Book, Clr, Line, Reminder, Txn};

fn clr(s: Status) -> Clr {
    match s {
        Status::Uncleared => Clr::No,
        Status::Cleared => Clr::Cleared,
        Status::Reconciled => Clr::Reconciled,
    }
}

/// (type value as in forms::ACCOUNT_TYPES), or None for an account the app doesn't keep yet.
fn account_type(k: Kind) -> Option<&'static str> {
    Some(match k {
        Kind::Checking | Kind::Other => "checking",
        Kind::Savings => "savings",
        Kind::Cash => "cash",
        Kind::Card => "card",
        Kind::Asset => "asset",
        Kind::Debt => "debt",
        Kind::Investment => return None,
    })
}

/// Quicken's own "Transfer" categories would read here as transfers to an account, so they get a name of their own.
fn quicken_cat(c: &str) -> String {
    match c.strip_prefix("Transfer") {
        Some(rest) if rest.is_empty() || rest.starts_with(':') => format!("Transfers (Quicken){rest}"),
        _ => c.to_string(),
    }
}

fn line(l: &qmac_reader::Line, names: &HashMap<i64, String>) -> Line {
    let cat = match l.transfer.and_then(|a| names.get(&a)) {
        Some(n) => format!("Transfer: {n}"),
        None => quicken_cat(&l.cat),
    };
    Line { cat, memo: l.memo.clone(), amt: l.amt, link: None, extra: Map::new() }
}

/// (category, split) for a transaction's or a bill's lines: one line is the category itself.
fn cat_and_split(lines: &[qmac_reader::Line], names: &HashMap<i64, String>) -> (String, Option<Vec<Line>>, String) {
    match lines {
        [] => (String::new(), None, String::new()),
        [l] => {
            let l = line(l, names);
            (l.cat, None, l.memo)
        }
        ls => (String::new(), Some(ls.iter().map(|l| line(l, names)).collect()), String::new()),
    }
}

/// How a bill that came in differs from Quicken's.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Odd {
    /// Its schedule is one the app can't follow: it comes once.
    Once,
    /// It falls on days the app follows only roughly.
    Rough,
    /// Quicken stops it on a date; the app keeps going.
    Ends,
    /// Quicken stops it after a number of times; the app keeps going.
    Counted,
}

pub(super) struct Built {
    pub(super) notes: Vec<String>,
    /// (bill id, how it differs, what to call it).
    pub(super) odd: Vec<(i64, Odd, String)>,
}

/// Replaces the book's accounts, categories, bills and paid-bill history with the Quicken file's. Returns notes on
/// what couldn't come in as it was.
pub fn to_book(q: &Quicken, book: &mut Book) -> Vec<String> {
    let b = build(q, book);
    let mut notes = b.notes;
    notes.extend(bill_notes(&b.odd, |_| true));
    notes
}

pub(super) fn build(q: &Quicken, book: &mut Book) -> Built {
    let mut notes = vec![];
    book.accounts.clear();
    book.reminders.clear();
    book.entered.clear();
    let mut names: HashMap<i64, String> = HashMap::new();
    let mut ids: HashMap<i64, String> = HashMap::new();
    let mut taken = BTreeSet::new();
    let mut left_out = vec![];
    for a in &q.accounts {
        let Some(ty) = account_type(a.kind) else {
            left_out.push(a.name.clone());
            continue;
        };
        // Transfers name their account, so names must differ.
        let base = if a.name.trim().is_empty() { "Account".to_string() } else { a.name.trim().to_string() };
        let name = free_name(&mut taken, &base, |n| format!("{base} ({n})"));
        let t = crate::forms::type_of(ty);
        let id = format!("a{}", book.next_id());
        names.insert(a.pk, name.clone());
        ids.insert(a.pk, id.clone());
        book.accounts.push(Account {
            id,
            group: t.group.into(),
            name,
            kind: t.kind.into(),
            sub: t.sub.map(Into::into),
            opening: a.opening,
            note: a.notes.clone(),
            acct_no: a.acct_no.clone(),
            closed: !a.active,
            hidden: false,
            txns: vec![],
            qid: qid(&a.guid),
            extra: Map::new(),
        });
    }
    if !left_out.is_empty() {
        notes.push(format!(
            "{} didn’t come in, because OpenQuickLedger doesn’t keep investments yet: {}.",
            count(left_out.len(), "investment account", "investment accounts"),
            left_out.join(", ")
        ));
    }

    let mut links: HashMap<(i64, i64), String> = HashMap::new();
    let mut bad_dates = 0;
    let mut no_account = vec![];
    let mut cats: BTreeSet<String> = q.categories.iter().map(|c| quicken_cat(c)).collect();
    for a in &q.accounts {
        let Some(ai) = ids.get(&a.pk).and_then(|id| book.accounts.iter().position(|b| &b.id == id)) else { continue };
        for t in &a.txns {
            if !is_iso(&t.date) {
                bad_dates += 1;
                continue;
            }
            if t.lines.iter().any(|l| l.transfer.is_some_and(|x| !names.contains_key(&x))) {
                no_account.push(format!("{}, {}", book.accounts[ai].name, mdy(&t.date)));
            }
            let (cat, mut split, line_memo) = cat_and_split(&t.lines, &names);
            // Both sides of a transfer get the same link: the key is the lower of the two (account, transaction).
            let mut link_to = |oa: i64, ot: i64| {
                let key = if (a.pk, t.pk) < (oa, ot) { (a.pk, t.pk) } else { (oa, ot) };
                let next = links.len() + 1;
                links.entry(key).or_insert_with(|| format!("Q{next}")).clone()
            };
            let link = match t.pair {
                Some((oa, ot)) if ot != 0 && ids.contains_key(&oa) && split.is_none() => Some(link_to(oa, ot)),
                _ => None,
            };
            for (l, q) in split.iter_mut().flatten().zip(&t.lines) {
                if let (Some(oa), Some(ot)) = (q.transfer, q.leg) {
                    if ids.contains_key(&oa) {
                        l.link = Some(link_to(oa, ot));
                    }
                }
            }
            for c in std::iter::once(&cat).chain(split.iter().flatten().map(|l| &l.cat)) {
                if !c.is_empty() && !is_xfer(c) {
                    cats.insert(c.clone());
                }
            }
            let id = book.next_id();
            book.accounts[ai].txns.push(Txn {
                id,
                date: t.date.clone(),
                num: t.num.clone(),
                payee: t.payee.clone(),
                cat,
                amt: t.amt,
                clr: clr(t.status),
                hand: false,
                link,
                memo: if t.memo.is_empty() { line_memo } else { t.memo.clone() },
                split,
                qid: qid(&t.guid),
                ..Txn::default()
            });
        }
        book.accounts[ai].sort_txns();
    }
    if bad_dates > 0 {
        notes.push(format!(
            "{} with a date that couldn’t be read didn’t come in.",
            count(bad_dates, "transaction", "transactions")
        ));
    }
    if !no_account.is_empty() {
        notes.push(format!(
            "{} to an account that didn’t come in (such as an investment account) came in with no \
            category: {}. Give {} a category in the register.",
            count(no_account.len(), "transfer", "transfers"),
            few(&no_account),
            pick(no_account.len(), "it", "them")
        ));
    }

    let mut odd = vec![];
    let mut no_date = 0;
    for sch in &q.schedules {
        let Some(acct) = ids.get(&sch.account) else { continue };
        if !is_iso(&sch.next) {
            no_date += 1;
            continue;
        }
        if sch.until.as_ref().is_some_and(|u| u < &sch.next) {
            continue;
        }
        let (cat, split, _) = cat_and_split(&sch.lines, &names);
        let id = book.next_id();
        let called = if sch.payee.is_empty() { "(no payee)".to_string() } else { sch.payee.clone() };
        match &sch.repeat {
            None => odd.push((id, Odd::Once, called.clone())),
            Some(_) if sch.rough => odd.push((id, Odd::Rough, called.clone())),
            Some(_) => {}
        }
        if let Some(u) = &sch.until {
            odd.push((id, Odd::Ends, format!("{called} ({})", mdy(u))));
        }
        if sch.counted {
            odd.push((id, Odd::Counted, called));
        }
        book.reminders.push(Reminder {
            id,
            payee: sch.payee.clone(),
            amt: sch.amt,
            acct: acct.clone(),
            cat,
            repeat: sch.repeat.clone().unwrap_or_else(|| "once".into()),
            next: sch.next.clone(),
            split,
            qid: qid(&sch.guid),
            anchor: sch.day,
            extra: Map::new(),
        });
    }
    if no_date > 0 {
        notes.push(format!("{} with no date didn’t come in.", count(no_date, "bill", "bills")));
    }
    if !cats.is_empty() {
        book.categories = cats.into_iter().collect();
    }
    book.income = q.income.iter().map(|c| quicken_cat(c)).collect();
    Built { notes, odd }
}

/// Notes on the bills (those `keep` keeps) whose schedule couldn't come in as Quicken has it.
pub(super) fn bill_notes(odd: &[(i64, Odd, String)], keep: impl Fn(i64) -> bool) -> Vec<String> {
    let of =
        |k: Odd| odd.iter().filter(|(id, o, _)| *o == k && keep(*id)).map(|(_, _, n)| n.clone()).collect::<Vec<_>>();
    let mut notes = vec![];
    let once = of(Odd::Once);
    if !once.is_empty() {
        notes.push(format!(
            "{} on a schedule OpenQuickLedger can’t follow, so {} to come only once: {}. Change {} in Bills.",
            count(once.len(), "bill repeats", "bills repeat"),
            pick(once.len(), "it is set", "they are set"),
            once.join(", "),
            pick(once.len(), "it", "them")
        ));
    }
    let rough = of(Odd::Rough);
    if !rough.is_empty() {
        notes.push(format!(
            "{} on days OpenQuickLedger follows only roughly (such as the second Tuesday, the last day, or \
            twice a month): {}. Check {} dates in Bills.",
            count(rough.len(), "bill comes", "bills come"),
            rough.join(", "),
            pick(rough.len(), "its", "their")
        ));
    }
    let ends = of(Odd::Ends);
    if !ends.is_empty() {
        notes.push(format!(
            "{} on a set date in Quicken, but OpenQuickLedger keeps reminding: {}. Delete {} in Bills then.",
            count(ends.len(), "bill stops", "bills stop"),
            ends.join(", "),
            pick(ends.len(), "it", "them")
        ));
    }
    let counted = of(Odd::Counted);
    if !counted.is_empty() {
        notes.push(format!(
            "{} after a set number of times in Quicken, but OpenQuickLedger keeps reminding: {}. Delete {} \
            in Bills when {} done.",
            count(counted.len(), "bill stops", "bills stop"),
            counted.join(", "),
            pick(counted.len(), "it", "them"),
            pick(counted.len(), "it is", "they are")
        ));
    }
    notes
}
