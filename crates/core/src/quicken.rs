//! Bringing in a Quicken 2017 file (crates/qmac-reader): the shell asks for the file and the reader reads a private
//! copy of it. During setup its accounts, transactions, categories and repeating bills become the book; later they
//! are added to it (`add_to_book`): an account with the same name and kind is merged, the rest come in as new ones.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use qmac_reader::{Kind, Quicken, ReadError, Status};
use serde_json::Map;

use crate::controller::Session;
use crate::format::{esc, is_iso};
use crate::import::ImportForm;
use crate::model::{Account, Book, Line, Reminder, Txn};


/// Reads the file at `path` into `book`, replacing its accounts, categories and bills. Returns what the person
/// should know about what came in, in plain words; or, when nothing could be read, why.
pub fn read_into(book: &mut Book, path: &str) -> Result<Vec<String>, String> {
    let (q, notes) = read(path)?;
    let mut all = to_book(&q, book);
    all.extend(notes);
    Ok(all)
}

/// Reads the file, with notes on what its own checks found.
fn read(path: &str) -> Result<(Quicken, Vec<String>), String> {
    let (q, report) = qmac_reader::read(Path::new(path)).map_err(|e| match e {
        ReadError::Missing => "There’s no Quicken file there. Choose the file whose name ends in .quicken2017.".to_string(),
        ReadError::NotQuicken => "That isn’t a Quicken 2017 file, or it has a password. If it has one, turn the password off in Quicken 2017, quit Quicken, then choose the file again.".to_string(),
        ReadError::Unreadable(why) => format!("Couldn’t read that file ({why}). Quit Quicken 2017 if it is open, then choose the file again."),
    })?;
    let mut notes = vec![];
    let splits = report.checks.first().map_or(0, |c| c.detail.len());
    if splits > 0 {
        notes.push(format!("{} whose lines don’t add up to its amount. Check {} against Quicken.",
            count(splits, "split transaction", "split transactions"), if splits == 1 { "it" } else { "them" }));
    }
    let unpaired = report.seen.unpaired.len();
    if unpaired > 0 {
        notes.push(format!("{} without its other side in the other account. Check {} against Quicken.",
            count(unpaired, "transfer", "transfers"), if unpaired == 1 { "it" } else { "them" }));
    }
    let sub_cent = report.seen.sub_cent.len();
    if sub_cent > 0 {
        notes.push(format!("{} had a part smaller than a cent and {} rounded to the nearest cent.",
            count(sub_cent, "amount", "amounts"), if sub_cent == 1 { "was" } else { "were" }));
    }
    Ok((q, notes))
}

/// File > Import Quicken 2017 File… after setup: adds the file to the book as one undoable step and shows what came in.
pub fn chosen(s: &mut Session, path: &str) {
    let (q, mut notes) = match read(path) {
        Ok(r) => r,
        Err(why) => return crate::import::open(s, ImportForm::Error { title: "Couldn’t bring in that file".into(), text: esc(&why) }),
    };
    let file = Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    s.push_undo(&format!("bringing in “{file}”"));
    let mut items = add_to_book(&q, &mut s.book);
    items.append(&mut notes);
    crate::import::open(s, ImportForm::Quicken { file, items });
}

/// Adds a Quicken file to a book in use. An account with the same name and kind is merged: its transactions not
/// already there (same date and amount; payee breaks a tie) come in, and it starts from Quicken's opening balance,
/// since Quicken holds its history. Other accounts come in as new ones, named apart from the book's. A transfer
/// whose other side was already there comes in on its own. Returns what happened, in plain words (HTML-escaped).
pub fn add_to_book(q: &Quicken, book: &mut Book) -> Vec<String> {
    let mut fresh = Book { seq: book.seq, ..Book::default() };
    let mut items: Vec<String> = to_book(q, &mut fresh).iter().map(|n| esc(n)).collect();
    book.seq = fresh.seq;
    let base = book.next_id();
    let relink = |l: &mut Option<String>| {
        if let Some(x) = l.as_mut() {
            *x = format!("Q{base}.{}", x.trim_start_matches('Q'));
        }
    };
    for t in fresh.accounts.iter_mut().flat_map(|a| a.txns.iter_mut()) {
        relink(&mut t.link);
        for l in t.split.iter_mut().flatten() {
            relink(&mut l.link);
        }
    }

    // Where each Quicken account goes: (its id in the book, merged), renaming the new ones that clash.
    let mut taken: BTreeSet<String> = book.accounts.iter().map(|a| a.name.to_lowercase()).collect();
    let mut target: HashMap<String, (String, bool)> = HashMap::new();
    let mut renames: Vec<(String, String)> = vec![];
    for fa in &fresh.accounts {
        if let Some(a) = book.accounts.iter().find(|a| a.name.to_lowercase() == fa.name.to_lowercase() && a.kind == fa.kind) {
            target.insert(fa.id.clone(), (a.id.clone(), true));
            renames.push((fa.name.clone(), a.name.clone()));
            continue;
        }
        let mut name = fa.name.clone();
        let mut n = 1;
        while !taken.insert(name.to_lowercase()) {
            name = if n == 1 { format!("{} (Quicken)", fa.name) } else { format!("{} (Quicken {n})", fa.name) };
            n += 1;
        }
        renames.push((fa.name.clone(), name));
        target.insert(fa.id.clone(), (fa.id.clone(), false));
    }
    let renamed = |cat: &mut String| {
        if let Some(n) = crate::model::xfer_target(cat) {
            if let Some((_, to)) = renames.iter().find(|(from, _)| from == n) {
                *cat = format!("Transfer: {to}");
            }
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

    let mut added_new = vec![];
    let mut added_links: Vec<String> = vec![];
    for (fa, (name_from, name_to)) in std::mem::take(&mut fresh.accounts).into_iter().zip(renames.iter()) {
        let (id, merged) = target[&fa.id].clone();
        let links = |t: &Txn| t.link.iter().chain(t.split.iter().flatten().filter_map(|l| l.link.as_ref())).cloned().collect::<Vec<_>>();
        if !merged {
            added_links.extend(fa.txns.iter().flat_map(links));
            added_new.push(if name_from == name_to { esc(name_to) } else { format!("{} (named “{}” in Quicken)", esc(name_to), esc(name_from)) });
            book.accounts.push(Account { name: name_to.clone(), ..fa });
            continue;
        }
        let ai = book.accounts.iter().position(|a| a.id == id).unwrap();
        let was = book.accounts[ai].balance();
        let mut used: BTreeSet<i64> = BTreeSet::new();
        let (mut came, mut there) = (0, 0);
        for t in fa.txns {
            let same = |x: &&Txn| x.date == t.date && x.amt == t.amt && !used.contains(&x.id);
            let a = &book.accounts[ai];
            let dup = a.txns.iter().filter(same).find(|x| x.payee.to_lowercase() == t.payee.to_lowercase())
                .or_else(|| a.txns.iter().find(same)).map(|x| x.id);
            match dup {
                Some(d) => {
                    used.insert(d);
                    there += 1;
                }
                None => {
                    added_links.extend(links(&t));
                    book.accounts[ai].txns.push(t);
                    came += 1;
                }
            }
        }
        let a = &mut book.accounts[ai];
        // History that wasn't here came in, so the account starts where Quicken's does.
        let restart = came > 0 && a.opening != fa.opening;
        if restart {
            a.opening = fa.opening;
        }
        a.sort_txns();
        let now = a.balance();
        let bal = |now: i64, was: i64| format!("its balance is {} (it was {})", crate::format::signed_money(now), crate::format::signed_money(was));
        items.push(format!("{}: {} came in{}.{}", esc(&a.name), count(came, "transaction", "transactions"),
            if there > 0 { format!(", {there} {} already there", if there == 1 { "was" } else { "were" }) } else { String::new() },
            if restart { format!(" It now starts from Quicken’s opening balance, so {}.", bal(now, was)) }
            else if now != was { format!(" So {}.", bal(now, was)) } else { String::new() }));
    }
    if !added_new.is_empty() {
        items.insert(0, format!("{} came in: {}.", count(added_new.len(), "new account", "new accounts"), added_new.join(", ")));
    }

    // A link with only one side in the book: its other side was already there, so this one stands alone.
    let mut seen: HashMap<String, usize> = HashMap::new();
    for t in book.accounts.iter().flat_map(|a| a.txns.iter()) {
        for l in t.link.iter().chain(t.split.iter().flatten().filter_map(|l| l.link.as_ref())) {
            *seen.entry(l.clone()).or_default() += 1;
        }
    }
    let lone: BTreeSet<String> = added_links.into_iter().filter(|l| seen.get(l) == Some(&1)).collect();
    if !lone.is_empty() {
        for t in book.accounts.iter_mut().flat_map(|a| a.txns.iter_mut()) {
            if t.link.as_ref().is_some_and(|l| lone.contains(l)) {
                t.link = None;
            }
            for l in t.split.iter_mut().flatten().filter(|l| l.link.as_ref().is_some_and(|x| lone.contains(x))) {
                l.link = None;
            }
        }
        items.push(format!("{} came in without {} other side, which was already in your accounts. Check {} against Quicken.",
            count(lone.len(), "transfer", "transfers"), if lone.len() == 1 { "its" } else { "their" },
            if lone.len() == 1 { "it" } else { "them" }));
    }

    let mut bills = 0;
    for mut r in fresh.reminders {
        let Some((acct, _)) = target.get(&r.acct) else { continue };
        r.acct = acct.clone();
        let there = book.reminders.iter().any(|b| b.acct == r.acct && b.amt == r.amt && b.payee.to_lowercase() == r.payee.to_lowercase());
        if !there {
            book.reminders.push(r);
            bills += 1;
        }
    }
    if bills > 0 {
        items.push(format!("{} came in. See them in Bills.", count(bills, "bill", "bills")));
    }
    for c in fresh.categories {
        if !book.categories.contains(&c) {
            book.categories.push(c);
        }
    }
    items
}

fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn clr(s: Status) -> String {
    match s {
        Status::Uncleared => "",
        Status::Cleared => "c",
        Status::Reconciled => "R",
    }.into()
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

fn line(l: &qmac_reader::Line, names: &HashMap<i64, String>) -> Line {
    let cat = match l.transfer.and_then(|a| names.get(&a)) {
        Some(n) => format!("Transfer: {n}"),
        None => l.cat.clone(),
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

/// Replaces the book's accounts, categories, bills and paid-bill history with the Quicken file's. Returns notes on
/// what couldn't come in as it was.
pub fn to_book(q: &Quicken, book: &mut Book) -> Vec<String> {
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
        let mut name = base.clone();
        let mut n = 1;
        while !taken.insert(name.clone()) {
            n += 1;
            name = format!("{base} ({n})");
        }
        let t = crate::forms::type_of(ty);
        let id = format!("a{}", book.next_id());
        names.insert(a.pk, name.clone());
        ids.insert(a.pk, id.clone());
        book.accounts.push(Account { id, group: t.4.into(), name, kind: t.2.into(), sub: t.3.map(Into::into),
            opening: a.opening, note: a.notes.clone(), acct_no: a.acct_no.clone(), closed: !a.active, hidden: false,
            txns: vec![], extra: Map::new() });
    }
    if !left_out.is_empty() {
        notes.push(format!("{} didn’t come in, because OpenQuickLedger doesn’t keep investments yet: {}.",
            count(left_out.len(), "investment account", "investment accounts"), left_out.join(", ")));
    }

    let mut links: HashMap<(i64, i64), String> = HashMap::new();
    let mut bad_dates = 0;
    let mut cats: BTreeSet<String> = q.categories.iter().cloned().collect();
    for a in &q.accounts {
        let Some(ai) = ids.get(&a.pk).and_then(|id| book.accounts.iter().position(|b| &b.id == id)) else { continue };
        for t in &a.txns {
            if !is_iso(&t.date) {
                bad_dates += 1;
                continue;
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
                if !c.is_empty() && !crate::model::is_xfer(c) {
                    cats.insert(c.clone());
                }
            }
            let id = book.next_id();
            book.accounts[ai].txns.push(Txn { id, date: t.date.clone(), num: t.num.clone(), payee: t.payee.clone(), cat,
                amt: t.amt, clr: clr(t.status), hand: false, link,
                memo: if t.memo.is_empty() { line_memo } else { t.memo.clone() }, split, unrev: None, dl: None,
                bank: None, fitid: None, extra: Map::new() });
        }
        book.accounts[ai].sort_txns();
    }
    if bad_dates > 0 {
        notes.push(format!("{} with a date that couldn’t be read didn’t come in.", count(bad_dates, "transaction", "transactions")));
    }

    let mut once = vec![];
    for sch in &q.schedules {
        let Some(acct) = ids.get(&sch.account) else { continue };
        if !is_iso(&sch.next) {
            continue;
        }
        let (cat, split, _) = cat_and_split(&sch.lines, &names);
        let repeat = sch.repeat.clone().unwrap_or_else(|| {
            once.push(if sch.payee.is_empty() { "(no payee)".to_string() } else { sch.payee.clone() });
            "once".into()
        });
        let id = book.next_id();
        book.reminders.push(Reminder { id, payee: sch.payee.clone(), amt: sch.amt, acct: acct.clone(), cat, repeat,
            next: sch.next.clone(), split, extra: Map::new() });
    }
    if !once.is_empty() {
        notes.push(format!("{} on a schedule OpenQuickLedger can’t follow, so {} only once: {}. Change {} in Bills.",
            count(once.len(), "bill repeats", "bills repeat"), if once.len() == 1 { "it is set to come" } else { "they are set to come" },
            once.join(", "), if once.len() == 1 { "it" } else { "them" }));
    }
    if !cats.is_empty() {
        book.categories = cats.into_iter().collect();
    }
    notes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> std::path::PathBuf {
        let name = std::thread::current().name().unwrap_or("quicken").replace("::", "-");
        let d = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp").join(name);
        let _ = std::fs::remove_dir_all(&d);
        let b = d.join("Home.quicken2017");
        qmac_reader::fixture::bundle(&b).unwrap();
        b
    }

    #[test]
    fn the_fixture_becomes_a_book_that_saves_and_loads() {
        let mut book = Book::default();
        let notes = read_into(&mut book, fixture().to_str().unwrap()).unwrap();
        let acct = |n: &str| book.acct_by_name(n).unwrap();
        assert_eq!(acct("Everyday Checking").balance(), 121_549);
        assert_eq!(acct("Everyday Checking").cleared(), 369_057);
        assert_eq!(acct("Rewards Visa").kind, "card");
        assert_eq!(acct("Rainy Day Savings").sub.as_deref(), Some("savings"));
        assert!(acct("Old Credit Union").closed);
        assert_eq!(acct("Car Loan").balance(), -1_165_000);

        let ck = acct("Everyday Checking");
        let to_savings = ck.txns.iter().find(|t| t.amt == -50_000).unwrap();
        assert_eq!(to_savings.cat, "Transfer: Rainy Day Savings");
        let (oa, ot) = book.find_linked(to_savings.link.as_deref(), to_savings.id).unwrap();
        assert_eq!((book.accounts[oa].name.as_str(), book.accounts[oa].txns[ot].cat.as_str()),
            ("Rainy Day Savings", "Transfer: Everyday Checking"));
        let payment = ck.txns.iter().find(|t| t.amt == -45_000).unwrap();
        assert_eq!(book.accounts[book.find_linked(payment.link.as_deref(), payment.id).unwrap().0].name, "Rewards Visa");
        let mortgage = ck.txns.iter().find(|t| t.num == "1043").unwrap();
        assert_eq!(mortgage.cat_text(), "Split (3)");
        let car = ck.txns.iter().find(|t| t.amt == -40_000).unwrap().clone();
        let leg = book.acct_by_name("Car Loan").unwrap().txns.iter().find(|t| t.amt == 35_000).unwrap().clone();
        assert_eq!(car.split.as_ref().unwrap()[1].cat, "Transfer: Car Loan");
        assert_eq!(book.split_of(&leg).map(|(_, t)| t.id), Some(car.id), "the loan's side points back at the split line");
        let mut b2 = book.clone();
        let ai = b2.accounts.iter().position(|a| a.name == "Everyday Checking").unwrap();
        b2.sync_transfer(ai, car.id);
        assert_eq!(b2.acct_by_name("Car Loan").unwrap().txns.len(), book.acct_by_name("Car Loan").unwrap().txns.len(),
            "saving the split again keeps the one leg");
        assert_eq!(ck.txns.iter().find(|t| t.amt == -9618).unwrap().memo, "weekly shop");

        assert!(book.categories.contains(&"Utilities: Water".to_string()));
        let water = book.reminders.iter().find(|r| r.payee == "City Water").unwrap();
        assert_eq!((water.repeat.as_str(), water.next.as_str(), water.cat.as_str()), ("monthly", "2027-01-06", "Utilities: Water"));
        assert_eq!(book.reminders.iter().find(|r| r.payee == "Corner Café").unwrap().repeat, "once");
        assert!(notes.iter().any(|n| n.contains("Corner Café") && n.contains("only once")), "{notes:?}");

        let saved = book.to_json();
        assert_eq!(Book::from_json(&saved).unwrap(), book);
    }

    fn quicken() -> Quicken {
        qmac_reader::read(&fixture()).unwrap().0
    }

    #[test]
    fn into_a_book_in_use_new_names_come_in_as_new_accounts() {
        let mut book = Book::from_json(include_str!("../fixtures/sample-book.json")).unwrap();
        let before: Vec<(String, i64)> = book.accounts.iter().map(|a| (a.name.clone(), a.balance())).collect();
        let n = book.accounts.len();
        let items = add_to_book(&quicken(), &mut book);
        assert!(items[0].starts_with("5 new accounts came in: Everyday Checking"), "{items:?}");
        assert_eq!(book.accounts.len(), n + 5);
        assert!(items.contains(&"House: 0 transactions came in.".to_string()), "same name and kind: merged, value kept: {items:?}");
        for (name, bal) in before {
            assert_eq!(book.acct_by_name(&name).unwrap().balance(), bal, "{name} is untouched");
        }
        assert_eq!(book.acct_by_name("Everyday Checking").unwrap().balance(), 121_549);
        let ck = book.acct_by_name("Everyday Checking").unwrap();
        let to_savings = ck.txns.iter().find(|t| t.amt == -50_000).unwrap();
        assert!(to_savings.link.as_deref().unwrap().starts_with('Q') && to_savings.link.as_deref().unwrap().contains('.'));
        assert_eq!(book.accounts[book.find_linked(to_savings.link.as_deref(), to_savings.id).unwrap().0].name, "Rainy Day Savings");
        let ids: BTreeSet<i64> = book.accounts.iter().flat_map(|a| a.txns.iter().map(|t| t.id)).collect();
        assert_eq!(ids.len(), book.accounts.iter().map(|a| a.txns.len()).sum::<usize>(), "every id is new");
        assert!(book.reminders.iter().any(|r| r.payee == "City Water" && book.acct(&r.acct).is_some()));
        assert_eq!(Book::from_json(&book.to_json()).unwrap(), book);
    }

    #[test]
    fn the_same_file_twice_merges_and_doubles_nothing() {
        let mut book = Book::default();
        read_into(&mut book, fixture().to_str().unwrap()).unwrap();
        let ck = book.accounts.iter().position(|a| a.name == "Everyday Checking").unwrap();
        let typed = Txn { id: book.next_id(), date: "2026-12-12".into(), payee: "Typed since".into(), amt: -1_000, ..book.accounts[ck].txns[0].clone() };
        book.accounts[ck].txns.push(Txn { link: None, split: None, cat: "Groceries".into(), ..typed });
        let counts: Vec<usize> = book.accounts.iter().map(|a| a.txns.len()).collect();
        let bills = book.reminders.len();
        let items = add_to_book(&quicken(), &mut book);
        assert_eq!(book.accounts.iter().map(|a| a.txns.len()).collect::<Vec<_>>(), counts, "{items:?}");
        assert_eq!(book.reminders.len(), bills);
        let ck = &book.accounts[ck];
        assert_eq!(ck.balance(), 121_549 - 1_000, "its history once, and the one typed since");
        assert!(items.iter().any(|i| i.starts_with("Everyday Checking: 0 transactions came in, 8 were already there.")), "{items:?}");
        assert!(!items.iter().any(|i| i.contains("without")), "no transfer lost its other side: {items:?}");
    }

    #[test]
    fn a_transfer_whose_other_side_is_already_there_comes_in_alone() {
        let mut book = Book::default();
        read_into(&mut book, fixture().to_str().unwrap()).unwrap();
        book.accounts.retain(|a| a.name != "Rainy Day Savings");
        let items = add_to_book(&quicken(), &mut book);
        assert!(items[0].starts_with("1 new account came in: Rainy Day Savings"), "{items:?}");
        let sav = book.acct_by_name("Rainy Day Savings").unwrap();
        let leg = sav.txns.iter().find(|t| t.amt == 50_000).unwrap();
        assert_eq!((leg.cat.as_str(), leg.link.as_deref()), ("Transfer: Everyday Checking", None));
        assert!(items.iter().any(|i| i.contains("without its other side") || i.contains("without their other side")), "{items:?}");
    }

    #[test]
    fn an_account_started_fresh_takes_quickens_history_and_opening() {
        let mut book = Book::default();
        read_into(&mut book, fixture().to_str().unwrap()).unwrap();
        let ck = book.accounts.iter().position(|a| a.name == "Everyday Checking").unwrap();
        let keep = book.accounts[ck].txns.len() - 2;
        let gone: i64 = book.accounts[ck].txns[..keep].iter().map(|t| t.amt).sum();
        book.accounts[ck].txns.drain(..keep);
        book.accounts[ck].opening += gone;
        let was = book.accounts[ck].balance();
        assert_eq!(was, 121_549, "set up with today's balance and the last two transactions");
        let items = add_to_book(&quicken(), &mut book);
        let ck = &book.accounts[ck];
        assert_eq!((ck.balance(), ck.txns.len()), (121_549, keep + 2), "{items:?}");
        assert!(items.iter().any(|i| i.starts_with(&format!("Everyday Checking: {keep} transactions came in, 2 were already there. It now starts from Quicken’s opening balance"))), "{items:?}");
    }

    #[test]
    fn a_name_taken_by_another_kind_of_account_is_kept_apart() {
        let mut book = Book::from_json(include_str!("../fixtures/sample-book.json")).unwrap();
        let visa = book.accounts.iter().position(|a| a.kind == "card").unwrap();
        book.accounts[visa].name = "Everyday Checking".into();
        let items = add_to_book(&quicken(), &mut book);
        assert!(book.acct_by_name("Everyday Checking (Quicken)").is_some(), "{items:?}");
        let sav = book.acct_by_name("Rainy Day Savings").unwrap();
        assert!(sav.txns.iter().any(|t| t.cat == "Transfer: Everyday Checking (Quicken)"), "transfers follow the new name");
        assert!(items[0].contains("Everyday Checking (Quicken) (named “Everyday Checking” in Quicken)"), "{items:?}");
    }

    #[test]
    fn unreadable_files_say_so_plainly() {
        let mut book = Book::default();
        let e = read_into(&mut book, "/nowhere/Home.quicken2017").unwrap_err();
        assert!(e.contains("no Quicken file there"), "{e}");
        let f = fixture().with_file_name("notes.txt");
        std::fs::write(&f, "hello").unwrap();
        assert!(read_into(&mut book, f.to_str().unwrap()).unwrap_err().contains("password"));
        assert_eq!(book, Book::default(), "nothing changed");
    }
}
