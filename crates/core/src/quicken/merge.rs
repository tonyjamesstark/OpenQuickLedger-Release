//! Adding a Quicken file to a book in use: where each account goes, which transactions and bills are already
//! there, and joining transfers to sides already in the book.

use std::collections::{BTreeSet, HashMap};

use qmac_reader::Quicken;

use super::build::{bill_notes, build};
use super::{count, few, free_name, pick};
use crate::format::{day_number, mdy, signed_money};
use crate::model::{xfer_target, Account, Book, Reminder, Txn};

/// Where a Quicken account goes in a book in use.
enum Place {
    /// Merged into the book's account at this index.
    Into(usize),
    /// Added, under this name.
    New(String),
}

/// What merging transactions found, across accounts.
#[derive(Default)]
struct Merge {
    /// Links of the transactions that came in.
    added_links: Vec<String>,
    /// A link of a transaction already in the book -> its slot there: (account index, transaction id, split line).
    there: HashMap<String, (usize, i64, Option<usize>)>,
    /// A transaction was compared without a Quicken ID on one side.
    without_ids: bool,
    /// Ones that came in beside one already there with the same amount within a week, but no ID to tell them apart.
    twice: Vec<String>,
}

/// Adds a Quicken file to a book in use. Each Quicken account goes into the book's account with its Quicken ID, else
/// one with the same name and kind; the rest come in as new accounts, named apart from the book's. A transaction or
/// bill with its Quicken ID already in the book is there already, wherever it is; one deleted here comes back.
/// Without an ID on one side, only the same date, payee and amount is the same transaction: anything less comes in,
/// as a copy the person can delete, rather than be lost. Returns what happened, in plain words.
pub fn add_to_book(q: &Quicken, book: &mut Book) -> Vec<String> {
    let mut fresh = Book { seq: book.seq, ..Book::default() };
    let built = build(q, &mut fresh);
    let mut items = built.notes;
    book.seq = fresh.seq;
    namespace_links(&mut fresh, book.next_id());
    let places = place(book, &fresh);
    retarget(&mut fresh, &places, book);

    let mut m = Merge::default();
    let mut new_names = vec![];
    let mut acct_ids: HashMap<String, String> = HashMap::new();
    let mut merged = vec![];
    let mut new_accts = vec![];
    for (fa, p) in std::mem::take(&mut fresh.accounts).into_iter().zip(places) {
        let ai = match p {
            Place::New(name) => {
                new_names.push(if name == fa.name {
                    name.clone()
                } else {
                    format!("{name} (named “{}” in Quicken)", fa.name)
                });
                acct_ids.insert(fa.id.clone(), fa.id.clone());
                book.accounts.push(Account { name, txns: vec![], ..fa.clone() });
                new_accts.push(book.accounts.len() - 1);
                merge_txns(book, book.accounts.len() - 1, fa.txns, &mut m);
                continue;
            }
            Place::Into(ai) => ai,
        };
        acct_ids.insert(fa.id.clone(), book.accounts[ai].id.clone());
        let was = book.accounts[ai].balance();
        let first = book.accounts[ai].txns.iter().map(|t| t.date.clone()).min();
        let (came, there) = merge_txns(book, ai, fa.txns, &mut m);
        let a = &mut book.accounts[ai];
        if a.qid.is_none() {
            a.qid = fa.qid;
        }
        // Older history than the account had came in, so it starts where Quicken's does.
        let older = a.txns.iter().any(|t| first.as_ref().is_none_or(|f| &t.date < f));
        let restart = came > 0 && older && a.opening != fa.opening;
        if restart {
            a.opening = fa.opening;
        }
        merged.push((ai, was, came, there, restart));
    }
    if !m.twice.is_empty() {
        items.push(format!(
            "{} may now show twice: {}. If one is a copy, delete it.",
            count(m.twice.len(), "transaction", "transactions"),
            few(&m.twice)
        ));
    }
    let (alone, dropped) = pair_lone_links(book, &m, &new_accts);
    for (ai, was, came, there, restart) in merged {
        let came = came - dropped.iter().filter(|&&x| x == ai).count();
        let a = &mut book.accounts[ai];
        a.sort_txns();
        let now = a.balance();
        let bal = format!("its balance is {} (it was {})", signed_money(now), signed_money(was));
        items.push(format!(
            "{}: {} came in{}.{}",
            a.name,
            count(came, "transaction", "transactions"),
            if there > 0 { format!(", {there} {} already there", pick(there, "was", "were")) } else { String::new() },
            if restart {
                format!(" It now starts from Quicken’s opening balance, so {bal}.")
            } else if now != was {
                format!(" So {bal}.")
            } else {
                String::new()
            }
        ));
    }
    if !new_names.is_empty() {
        items.insert(
            0,
            format!("{} came in: {}.", count(new_names.len(), "new account", "new accounts"), new_names.join(", ")),
        );
    }
    if m.without_ids {
        items.insert(
            0,
            "Some transactions here weren’t brought in from Quicken, so they were matched by date, payee and amount. \
            If there are similar transactions in your file, double check there are no duplicated or dropped \
            transactions."
                .into(),
        );
    }
    if alone > 0 {
        items.push(format!(
            "{} came in without {} other side, which was already in your accounts. Check {} against Quicken.",
            count(alone, "transfer", "transfers"),
            pick(alone, "its", "their"),
            pick(alone, "it", "them")
        ));
    }

    let mut bills = BTreeSet::new();
    for mut r in std::mem::take(&mut fresh.reminders) {
        let Some(acct) = acct_ids.get(&r.acct) else { continue };
        r.acct = acct.clone();
        if let Some(q) = &r.qid {
            if book.reminders.iter().any(|b| b.qid.as_ref() == Some(q)) || book.ended_bills.contains(q) {
                continue;
            }
        }
        let same = |b: &&mut Reminder| {
            b.qid.is_none() && b.acct == r.acct && b.amt == r.amt && b.payee.to_lowercase() == r.payee.to_lowercase()
        };
        if let Some(b) = book.reminders.iter_mut().find(same) {
            b.qid = r.qid;
            continue;
        }
        bills.insert(r.id);
        book.reminders.push(r);
    }
    if !bills.is_empty() {
        items.push(format!(
            "{} came in. See {} in Bills.",
            count(bills.len(), "bill", "bills"),
            pick(bills.len(), "it", "them")
        ));
    }
    items.extend(bill_notes(&built.odd, |id| bills.contains(&id)));
    for c in fresh.categories {
        if !book.categories.contains(&c) {
            book.categories.push(c);
        }
    }
    for c in fresh.income {
        if !book.income.contains(&c) {
            book.income.push(c);
        }
    }
    debug_assert_eq!(book.bad_links(), Vec::<String>::new());
    items
}

/// Gives the file's transfer links a prefix of their own, so they can't meet the book's.
fn namespace_links(fresh: &mut Book, base: i64) {
    let relink = |l: &mut Option<String>| {
        if let Some(x) = l.as_mut() {
            *x = format!("Q{base}.{}", x.trim_start_matches('Q'));
        }
    };
    for t in fresh.accounts.iter_mut().flat_map(|a| a.txns.iter_mut()) {
        relink(&mut t.link);
        t.split.iter_mut().flatten().for_each(|l| relink(&mut l.link));
    }
}

/// Where each of the file's accounts goes: its Quicken ID first, then the same name (exact, then in any case) and
/// kind, never two to one account, and never into an account that holds another Quicken account.
fn place(book: &Book, fresh: &Book) -> Vec<Place> {
    let mut used = BTreeSet::new();
    let mut taken: BTreeSet<String> = book.accounts.iter().map(|a| a.name.to_lowercase()).collect();
    fresh
        .accounts
        .iter()
        .map(|fa| {
            let by_id = fa.qid.as_ref().and_then(|q| book.accounts.iter().position(|a| a.qid.as_ref() == Some(q)));
            let fits = |i: usize, a: &Account| {
                !used.contains(&i) && a.kind == fa.kind && (a.qid.is_none() || fa.qid.is_none() || a.qid == fa.qid)
            };
            let named = |same: &dyn Fn(&str) -> bool| {
                book.accounts.iter().enumerate().find(|(i, a)| fits(*i, a) && same(&a.name)).map(|(i, _)| i)
            };
            let at = by_id
                .filter(|i| !used.contains(i))
                .or_else(|| named(&|n| n == fa.name))
                .or_else(|| named(&|n| n.to_lowercase() == fa.name.to_lowercase()));
            match at {
                Some(i) => {
                    used.insert(i);
                    Place::Into(i)
                }
                None => Place::New(free_name(&mut taken, &fa.name, |n| match n {
                    2 => format!("{} (Quicken)", fa.name),
                    n => format!("{} (Quicken {})", fa.name, n - 1),
                })),
            }
        })
        .collect()
}

/// Points the file's transfers at the names their accounts have in the book.
fn retarget(fresh: &mut Book, places: &[Place], book: &Book) {
    let renames: HashMap<String, String> = fresh
        .accounts
        .iter()
        .zip(places)
        .map(|(fa, p)| match p {
            Place::Into(i) => (fa.name.clone(), book.accounts[*i].name.clone()),
            Place::New(n) => (fa.name.clone(), n.clone()),
        })
        .collect();
    let renamed = |cat: &mut String| {
        if let Some(to) = xfer_target(cat).and_then(|n| renames.get(n)) {
            *cat = format!("Transfer: {to}");
        }
    };
    for t in fresh.accounts.iter_mut().flat_map(|a| a.txns.iter_mut()) {
        renamed(&mut t.cat);
        t.split.iter_mut().flatten().for_each(|l| renamed(&mut l.cat));
    }
    for r in fresh.reminders.iter_mut() {
        renamed(&mut r.cat);
        r.split.iter_mut().flatten().for_each(|l| renamed(&mut l.cat));
    }
}

/// Brings the file's transactions for one account into the book's account `ai`. Returns (came in, already there).
fn merge_txns(book: &mut Book, ai: usize, txns: Vec<Txn>, m: &mut Merge) -> (usize, usize) {
    let mut used: BTreeSet<i64> = BTreeSet::new();
    let (mut came, mut there) = (0, 0);
    for t in txns {
        let mut found = t.qid.as_ref().and_then(|q| {
            book.accounts
                .iter()
                .enumerate()
                .find_map(|(i, a)| a.txns.iter().find(|x| x.qid.as_ref() == Some(q)).map(|x| (i, x.id)))
        });
        if found.is_none() {
            let a = &book.accounts[ai];
            let blind = |x: &Txn| t.qid.is_none() || x.qid.is_none();
            m.without_ids |= a.txns.iter().any(blind);
            let open = |x: &&Txn| !used.contains(&x.id) && x.amt == t.amt && blind(x);
            let same = |x: &&Txn| open(x) && x.date == t.date && x.payee.to_lowercase() == t.payee.to_lowercase();
            found = a.txns.iter().find(same).map(|x| (ai, x.id));
            if found.is_none() && a.txns.iter().any(|x| open(&x) && apart(&x.date, &t.date) <= 7) {
                m.twice.push(format!("{}, {}, {} {}", a.name, mdy(&t.date), t.payee, signed_money(t.amt)));
            }
        }
        match found {
            Some((bi, id)) => {
                used.insert(id);
                there += 1;
                if let Some(x) = book.accounts[bi].txns.iter_mut().find(|x| x.id == id) {
                    if x.qid.is_none() {
                        x.qid = t.qid.clone();
                    }
                }
                for (l, line) in t.link.iter().map(|l| (l, None)).chain(
                    t.split.iter().flatten().enumerate().filter_map(|(k, l)| l.link.as_ref().map(|x| (x, Some(k)))),
                ) {
                    m.there.insert(l.clone(), (bi, id, line));
                }
            }
            None => {
                m.added_links.extend(t.links().cloned());
                book.accounts[ai].txns.push(t);
                came += 1;
            }
        }
    }
    (came, there)
}

fn apart(a: &str, b: &str) -> i64 {
    (day_number(a) - day_number(b)).abs()
}

/// A transfer that came in whose other side was already in the book is joined to that side, when the side still is a
/// transfer to it and isn't joined to another. When that side was changed here to something else (a plain category,
/// or a transfer to another account), the one that came in goes again, since the change took it away: the change
/// stands. In an account that came back whole it stands alone, as it does otherwise.
/// Returns how many stand alone, and the account of each that went.
fn pair_lone_links(book: &mut Book, m: &Merge, new: &[usize]) -> (usize, Vec<usize>) {
    let mut uses: HashMap<String, usize> = HashMap::new();
    for t in book.accounts.iter().flat_map(|a| a.txns.iter()) {
        t.links().for_each(|l| *uses.entry(l.clone()).or_default() += 1);
    }
    let lone: BTreeSet<&String> = m.added_links.iter().filter(|l| uses.get(*l) == Some(&1)).collect();
    let mut alone = BTreeSet::new();
    let mut gone = vec![];
    for l in lone {
        // (account, transaction, account name, whether the link is the whole transaction's rather than a line's)
        let came = book.accounts.iter().enumerate().find_map(|(ai, a)| {
            a.txns
                .iter()
                .find(|t| t.links().any(|x| x == l))
                .map(|t| (ai, t.id, a.name.clone(), t.link.as_ref() == Some(l)))
        });
        let Some(&(bi, id, line)) = m.there.get(l) else {
            alone.insert(l.clone());
            continue;
        };
        let Some(t) = book.accounts[bi].txns.iter_mut().find(|x| x.id == id) else { continue };
        let (cat, link) = match line {
            None if t.split.is_none() => (&t.cat, &mut t.link),
            Some(k) => match t.split.as_mut().and_then(|ls| ls.get_mut(k)) {
                Some(x) => (&x.cat, &mut x.link),
                None => {
                    alone.insert(l.clone());
                    continue;
                }
            },
            None => {
                alone.insert(l.clone());
                continue;
            }
        };
        let to_it = came.as_ref().is_some_and(|(_, _, name, _)| xfer_target(cat) == Some(name.as_str()));
        let free = link.as_ref().is_none_or(|x| uses.get(x).copied().unwrap_or(0) <= 1);
        match (to_it, free, came) {
            (true, true, _) => *link = Some(l.clone()),
            (false, _, Some((ai, cid, _, true))) if !new.contains(&ai) => {
                book.accounts[ai].txns.retain(|x| x.id != cid);
                gone.push(ai);
            }
            _ => {
                alone.insert(l.clone());
            }
        }
    }
    for t in book.accounts.iter_mut().flat_map(|a| a.txns.iter_mut()) {
        if t.link.as_ref().is_some_and(|l| alone.contains(l)) {
            t.link = None;
        }
        for x in t.split.iter_mut().flatten().filter(|x| x.link.as_ref().is_some_and(|l| alone.contains(l))) {
            x.link = None;
        }
    }
    (alone.len(), gone)
}
