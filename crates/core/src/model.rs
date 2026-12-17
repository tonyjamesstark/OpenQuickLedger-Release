//! The book: everything the user has entered, and the money rules on it. Saved as one JSON document (version 1,
//! the same shape the first JavaScript app wrote). Fields a type doesn't name yet are kept in `extra`, so a
//! file always round-trips whole. The encrypted store (`crates/store`) keeps it as one document.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::format::{add_days, is_iso, m, total};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Book {
    #[serde(default = "one")]
    pub v: u32,
    pub seq: i64,
    #[serde(default)]
    pub dl_seq: i64,
    pub categories: Vec<String>,
    /// Categories that count as income in reports, from Quicken's category type. Names starting "Income" count too.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub income: Vec<String>,
    pub groups: Vec<Group>,
    pub accounts: Vec<Account>,
    pub reminders: Vec<Reminder>,
    pub entered: Vec<Entered>,
    #[serde(default)]
    pub security: Security,
    /// The first-run step to reopen at, or None once setup is finished.
    #[serde(default)]
    pub setup: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

fn one() -> u32 {
    1
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Group {
    pub id: String,
    pub name: String,
    pub chip: String,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: String,
    pub group: String,
    pub name: String,
    /// bank, card, asset or debt.
    pub kind: String,
    /// The register's sub-type where it differs from `kind`: savings or cash.
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "type")]
    pub sub: Option<String>,
    pub opening: i64,
    #[serde(default)]
    pub note: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acct_no: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub closed: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    pub txns: Vec<Txn>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

fn is_false(b: &bool) -> bool {
    !b
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Line {
    pub cat: String,
    #[serde(default)]
    pub memo: String,
    pub amt: i64,
    /// A transfer line: pairs it with its leg in the other account.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Txn {
    pub id: i64,
    pub date: String,
    #[serde(default)]
    pub num: String,
    pub payee: String,
    #[serde(default)]
    pub cat: String,
    pub amt: i64,
    /// "" not cleared, "c" cleared, "R" reconciled.
    #[serde(default)]
    pub clr: String,
    /// Typed by hand (shown in the handwriting style in the Checkbook look).
    #[serde(default)]
    pub hand: bool,
    /// Pairs the two legs of a transfer.
    #[serde(default)]
    pub link: Option<String>,
    #[serde(default)]
    pub memo: String,
    #[serde(default)]
    pub split: Option<Vec<Line>>,
    /// From the bank and not yet reviewed: "new", or "match" when it matched one typed by hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unrev: Option<String>,
    /// The import batch it came in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dl: Option<i64>,
    /// The bank's own description, when the payee was renamed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bank: Option<String>,
    /// The bank's id for it, so the same download is never brought in twice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fitid: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Reminder {
    pub id: i64,
    pub payee: String,
    pub amt: i64,
    pub acct: String,
    #[serde(default)]
    pub cat: String,
    pub repeat: String,
    pub next: String,
    #[serde(default)]
    pub split: Option<Vec<Line>>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Entered {
    pub id: i64,
    pub payee: String,
    pub acct: String,
    pub date: String,
    pub amt: i64,
    pub txn_id: i64,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Security {
    pub pw_hash: Option<String>,
    pub key_hash: Option<String>,
    pub key_saved: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

pub const DEFAULT_CATEGORIES: [&str; 27] = ["Auto: Fuel", "Auto: Insurance", "Auto: Service", "Bank Fees", "Cash",
    "Clothing", "Dining", "Entertainment", "Gifts: Charity", "Gifts: Family", "Groceries", "Home Repair", "Household",
    "Income: Interest", "Income: Other", "Income: Pension", "Income: Social Security", "Insurance", "Interest Paid",
    "Medical", "Mortgage Interest", "Taxes", "Travel", "Utilities: Electric", "Utilities: Gas", "Utilities: Phone",
    "Utilities: Water"];

impl Default for Book {
    fn default() -> Self {
        let group = |id: &str, name: &str, chip: &str| Group { id: id.into(), name: name.into(), chip: chip.into(), extra: Map::new() };
        Book {
            v: 1,
            seq: 0,
            dl_seq: 0,
            categories: DEFAULT_CATEGORIES.iter().map(|s| s.to_string()).collect(),
            income: vec![],
            groups: vec![
                group("banking", "Banking", "var(--bank)"),
                group("cards", "Credit Cards", "var(--card)"),
                group("property", "Property & Debt", "var(--prop)"),
            ],
            accounts: vec![],
            reminders: vec![],
            entered: vec![],
            security: Security::default(),
            setup: Some("welcome".into()),
            extra: Map::new(),
        }
    }
}

/// Why a saved book couldn't be used.
#[derive(Debug, PartialEq)]
pub enum LoadError {
    Damaged,
}

impl Book {
    /// Reads a saved book, or says it is damaged: anything that isn't the version-1 shape, a date that isn't a real
    /// YYYY-MM-DD date, or an amount of i64::MIN (which can't be negated).
    pub fn from_json(text: &str) -> Result<Book, LoadError> {
        let b: Book = serde_json::from_str(text).map_err(|_| LoadError::Damaged)?;
        if b.sound() { Ok(b) } else { Err(LoadError::Damaged) }
    }

    fn sound(&self) -> bool {
        let amt = |c: i64| c != i64::MIN;
        let lines = |l: &Option<Vec<Line>>| l.iter().flatten().all(|l| amt(l.amt));
        self.accounts.iter().all(|a| amt(a.opening)
                && a.txns.iter().all(|t| is_iso(&t.date) && amt(t.amt) && lines(&t.split)))
            && self.reminders.iter().all(|r| is_iso(&r.next) && amt(r.amt) && lines(&r.split))
            && self.entered.iter().all(|e| is_iso(&e.date) && amt(e.amt))
            && self.security.key_saved.as_deref().is_none_or(is_iso)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("a book always serializes")
    }

    pub fn next_id(&mut self) -> i64 {
        self.seq += 1;
        self.seq
    }

    pub fn acct(&self, id: &str) -> Option<&Account> {
        self.accounts.iter().find(|a| a.id == id)
    }

    pub fn acct_mut(&mut self, id: &str) -> Option<&mut Account> {
        self.accounts.iter_mut().find(|a| a.id == id)
    }

    pub fn acct_by_name(&self, name: &str) -> Option<&Account> {
        self.accounts.iter().find(|a| a.name == name)
    }

    pub fn net_worth(&self) -> i64 {
        total(self.accounts.iter().map(Account::balance))
    }

    /// The other leg of a transfer: (account index, transaction index).
    pub fn find_linked(&self, link: Option<&str>, not_id: i64) -> Option<(usize, usize)> {
        let link = link?;
        for (ai, a) in self.accounts.iter().enumerate() {
            for (ti, t) in a.txns.iter().enumerate() {
                if t.link.as_deref() == Some(link) && t.id != not_id {
                    return Some((ai, ti));
                }
            }
        }
        None
    }

    /// Keeps a transfer's other legs in step with `txn_id` in account `ai`: for a plain transaction, the one leg its
    /// "Transfer: <account>" category names; for a split, one leg per transfer line. Legs are made, moved, updated,
    /// or removed when nothing names them any more.
    pub fn sync_transfer(&mut self, ai: usize, txn_id: i64) {
        let Some(t) = self.accounts[ai].txns.iter().find(|t| t.id == txn_id).cloned() else { return };
        let from = format!("Transfer: {}", self.accounts[ai].name);
        let target = |b: &Book, cat: &str| xfer_target(cat).and_then(|n| b.accounts.iter().position(|a| a.name == n)).filter(|&x| x != ai);
        let whole = if t.split.is_none() { target(self, &t.cat) } else { None };
        let other = self.find_linked(t.link.as_deref(), t.id);
        match whole {
            None => {
                if let Some((oa, ot)) = other {
                    self.accounts[oa].txns.remove(ot);
                }
                self.set_link(ai, txn_id, None);
            }
            Some(to) => {
                let link = t.link.clone().unwrap_or_else(|| format!("L{}", self.next_id()));
                self.set_link(ai, txn_id, Some(link.clone()));
                self.put_leg(to, other, Leg { link, date: &t.date, payee: &t.payee, amt: -t.amt, cat: &from, memo: None, hand: t.hand });
            }
        }
        for (k, l) in t.split.iter().flatten().enumerate() {
            let owned = l.link.clone().filter(|lk| !self.line_elsewhere(lk, txn_id));
            let leg = owned.as_deref().and_then(|lk| self.find_linked(Some(lk), txn_id));
            let link = match target(self, &l.cat) {
                None => {
                    if let Some((oa, ot)) = leg {
                        self.accounts[oa].txns.remove(ot);
                    }
                    None
                }
                Some(to) => {
                    let link = owned.unwrap_or_else(|| format!("L{}", self.next_id()));
                    self.put_leg(to, leg, Leg { link: link.clone(), date: &t.date, payee: &t.payee, amt: -l.amt, cat: &from,
                        memo: Some(&l.memo), hand: t.hand });
                    Some(link)
                }
            };
            if let Some(line) = self.accounts[ai].txns.iter_mut().find(|t| t.id == txn_id)
                .and_then(|t| t.split.as_mut()).and_then(|ls| ls.get_mut(k)) {
                line.link = link;
            }
        }
    }

    /// Removes the legs of split lines that are gone: each of `links` that no split line names any more.
    pub fn drop_legs(&mut self, links: &[String]) {
        for lk in links {
            if !self.line_elsewhere(lk, i64::MIN) {
                for a in &mut self.accounts {
                    a.txns.retain(|t| t.link.as_deref() != Some(lk));
                }
            }
        }
    }

    /// The split a leg belongs to, when its other side is one line of a split: (account index, transaction).
    pub fn split_of(&self, leg: &Txn) -> Option<(usize, &Txn)> {
        let lk = leg.link.as_deref()?;
        self.accounts.iter().enumerate().find_map(|(ai, a)| a.txns.iter()
            .find(|t| t.split.iter().flatten().any(|l| l.link.as_deref() == Some(lk))).map(|t| (ai, t)))
    }

    /// Whether a split line of a transaction other than `not_id` carries `link` (a copy made by Duplicate,
    /// autofill or a bill, whose leg belongs to the original).
    fn line_elsewhere(&self, link: &str, not_id: i64) -> bool {
        self.accounts.iter().flat_map(|a| &a.txns).filter(|t| t.id != not_id)
            .any(|t| t.split.iter().flatten().any(|l| l.link.as_deref() == Some(link)))
    }

    /// Updates the leg at `at` when it is in account `to`; otherwise removes it and makes a new one there.
    fn put_leg(&mut self, to: usize, at: Option<(usize, usize)>, leg: Leg) {
        match at {
            Some((oa, ot)) if oa == to => {
                let o = &mut self.accounts[oa].txns[ot];
                o.date = leg.date.to_string();
                o.payee = leg.payee.to_string();
                o.amt = leg.amt;
                o.cat = leg.cat.to_string();
                if let Some(memo) = leg.memo {
                    o.memo = memo.to_string();
                }
                o.split = None;
            }
            _ => {
                if let Some((oa, ot)) = at {
                    self.accounts[oa].txns.remove(ot);
                }
                let id = self.next_id();
                self.accounts[to].txns.push(Txn { id, date: leg.date.to_string(), num: String::new(), payee: leg.payee.to_string(),
                    cat: leg.cat.to_string(), amt: leg.amt, clr: String::new(), hand: leg.hand, link: Some(leg.link),
                    memo: leg.memo.unwrap_or_default().to_string(), split: None, unrev: None, dl: None, bank: None, fitid: None, extra: Map::new() });
            }
        }
        self.accounts[to].sort_txns();
    }

    fn set_link(&mut self, ai: usize, txn_id: i64, link: Option<String>) {
        if let Some(t) = self.accounts[ai].txns.iter_mut().find(|t| t.id == txn_id) {
            t.link = link;
        }
    }

    /// Payees in every account, each once, sorted.
    pub fn payees(&self) -> Vec<String> {
        let mut p: Vec<String> = self.accounts.iter().flat_map(|a| a.txns.iter().map(|t| t.payee.clone())).collect();
        p.sort();
        p.dedup();
        p
    }
}

struct Leg<'a> {
    link: String,
    date: &'a str,
    payee: &'a str,
    amt: i64,
    cat: &'a str,
    /// A split line's memo; None leaves a whole transfer's other memo as it is.
    memo: Option<&'a str>,
    hand: bool,
}

/// "Transfer: BofA Visa" -> "BofA Visa".
pub fn xfer_target(cat: &str) -> Option<&str> {
    cat.strip_prefix("Transfer: ")
}

pub fn is_xfer(cat: &str) -> bool {
    cat.starts_with("Transfer: ")
}

impl Account {
    pub fn balance(&self) -> i64 {
        total(std::iter::once(self.opening).chain(self.txns.iter().map(|t| t.amt)))
    }

    pub fn cleared(&self) -> i64 {
        total(std::iter::once(self.opening).chain(self.txns.iter().filter(|t| !t.clr.is_empty()).map(|t| t.amt)))
    }

    /// Quicken 2017's money-out / money-in column names per account type (AccountTypes.plist).
    pub fn labels(&self) -> (&'static str, &'static str) {
        match self.sub.as_deref().unwrap_or(&self.kind) {
            "savings" => ("Withdrawal", "Deposit"),
            "card" => ("Charge", "Payment"),
            "cash" => ("Spend", "Receive"),
            "asset" => ("Decrease", "Increase"),
            "debt" => ("Increase", "Decrease"),
            _ => ("Payment", "Deposit"),
        }
    }

    pub fn sort_txns(&mut self) {
        self.txns.sort_by(|x, y| x.date.cmp(&y.date).then(x.id.cmp(&y.id)));
    }

    pub fn txn(&self, id: i64) -> Option<&Txn> {
        self.txns.iter().find(|t| t.id == id)
    }

    pub fn last_dl(&self) -> Option<i64> {
        self.extra.get("lastDl").and_then(Value::as_i64)
    }

    pub fn str_extra(&self, key: &str) -> Option<&str> {
        self.extra.get(key).and_then(Value::as_str)
    }
}

impl Txn {
    pub fn cat_text(&self) -> String {
        match &self.split {
            Some(s) => format!("Split ({})", s.len()),
            None => self.cat.clone(),
        }
    }
}

/// The register's filter bar.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Filters {
    pub date: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub status: String,
    pub q: String,
}

impl Default for Filters {
    fn default() -> Self {
        Filters { date: "all".into(), kind: "all".into(), status: "any".into(), q: String::new() }
    }
}

impl Filters {
    pub fn active(&self) -> bool {
        *self != Filters::default()
    }

    pub fn set(&mut self, key: &str, value: &str) {
        let v = value.to_string();
        match key {
            "date" => self.date = v,
            "type" => self.kind = v,
            "status" => self.status = v,
            "q" => self.q = v,
            _ => {}
        }
    }

    pub fn shows(&self, t: &Txn, a: &Account, today: &str) -> bool {
        let month = |d: &str| d[..7].to_string();
        match self.date.as_str() {
            "month" if month(&t.date) != month(today) => return false,
            "last30" if t.date.as_str() < add_days(today, -30).as_str() || t.date.as_str() > today => return false,
            "lastmonth" if month(&t.date) != month(&add_days(&format!("{}01", &today[..8]), -1)) => return false,
            "year" if t.date[..4] != today[..4] => return false,
            _ => {}
        }
        match self.kind.as_str() {
            "out" if t.amt >= 0 => return false,
            "in" if t.amt <= 0 => return false,
            _ => {}
        }
        let ok = match self.status.as_str() {
            "unc" => t.clr.is_empty(),
            "clr" => t.clr == "c",
            "rec" => t.clr == "R",
            "unrev" => t.unrev.is_some(),
            "uncat" => t.cat.is_empty() && t.split.is_none(),
            "lastdl" => t.dl.is_some() && t.dl == a.last_dl(),
            _ => true,
        };
        if !ok {
            return false;
        }
        let q = self.q.trim().to_lowercase();
        if q.is_empty() {
            return true;
        }
        let mut hay = vec![t.payee.clone(), t.cat_text(), t.num.clone(), t.memo.clone(), m(t.amt.abs()),
            format!("{}.{:02}", t.amt.abs() / 100, t.amt.abs() % 100)];
        for l in t.split.iter().flatten() {
            hay.push(l.cat.clone());
            hay.push(l.memo.clone());
        }
        hay.join(" ").to_lowercase().contains(q.trim_start_matches('$'))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn sample() -> Book {
        Book::from_json(include_str!("../fixtures/sample-book.json")).unwrap()
    }

    #[test]
    fn sample_round_trips_whole() {
        let text = include_str!("../fixtures/sample-book.json");
        let a: Value = serde_json::from_str(text).unwrap();
        let b: Value = serde_json::from_str(&sample().to_json()).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn fields_from_a_newer_version_survive_a_save() {
        let mut v: Value = serde_json::from_str(&sample().to_json()).unwrap();
        v["futureKey"] = 7.into();
        v["groups"][0]["color"] = "teal".into();
        v["accounts"][0]["futureAcct"] = true.into();
        v["accounts"][0]["txns"][0]["futureTxn"] = 1.into();
        v["security"]["futureSec"] = "x".into();
        v["reminders"][0]["futureRem"] = 2.into();
        let split = v["accounts"].as_array_mut().unwrap().iter_mut()
            .flat_map(|a| a["txns"].as_array_mut().unwrap().iter_mut())
            .find(|t| t["split"].is_array()).expect("the sample has a split");
        split["split"][0]["futureLine"] = 3.into();
        let back: Value = serde_json::from_str(&Book::from_json(&v.to_string()).unwrap().to_json()).unwrap();
        assert_eq!(back, v);
    }

    #[test]
    fn bad_dates_and_unnegatable_amounts_are_damaged() {
        let good: Value = serde_json::from_str(&sample().to_json()).unwrap();
        let breaks: [(&str, fn(&mut Value)); 8] = [
            ("short date", |v| v["accounts"][0]["txns"][0]["date"] = "20".into()),
            ("not a real day", |v| v["accounts"][0]["txns"][0]["date"] = "2026-02-30".into()),
            ("multibyte date", |v| v["accounts"][0]["txns"][0]["date"] = "2026-1é-01".into()),
            ("i64::MIN amount", |v| v["accounts"][0]["txns"][0]["amt"] = i64::MIN.into()),
            ("i64::MIN opening", |v| v["accounts"][0]["opening"] = i64::MIN.into()),
            ("reminder date", |v| v["reminders"][0]["next"] = "soon".into()),
            ("amount past i64", |v| v["reminders"][0]["amt"] = (u64::MAX).into()),
            ("key date", |v| v["security"]["keySaved"] = "yesterday".into()),
        ];
        for (what, f) in breaks {
            let mut v = good.clone();
            f(&mut v);
            assert_eq!(Book::from_json(&v.to_string()), Err(LoadError::Damaged), "{what}");
        }
        let mut v = good.clone();
        v["accounts"][0]["txns"][0]["amt"] = (-i64::MAX).into();
        assert!(Book::from_json(&v.to_string()).is_ok(), "the largest amounts still load");
    }

    #[test]
    fn sums_stop_at_the_largest_amount_instead_of_wrapping() {
        let mut b = sample();
        for a in &mut b.accounts {
            a.opening = i64::MAX - 1;
            for t in &mut a.txns {
                t.amt = i64::MAX - 7;
            }
        }
        assert_eq!(b.net_worth(), i64::MAX);
        assert_eq!(b.accounts[0].balance(), i64::MAX);
        for a in &mut b.accounts {
            a.opening = -i64::MAX;
            for t in &mut a.txns {
                t.amt = -i64::MAX;
            }
        }
        assert_eq!(b.net_worth(), -i64::MAX, "never i64::MIN, so it can be negated");
        let mut s = crate::controller::tests::sample();
        s.replace_book(&b.to_json()).unwrap();
        for v in ["view-reports", "view-bills", "view-all", "reconcile"] {
            crate::controller::tests::go(&mut s, crate::controller::Intent::Menu { id: v.into() });
        }
        for id in ["cat", "payee", "incexp", "worth", "txns"] {
            crate::controller::tests::go(&mut s, crate::controller::Intent::RepOpen { id: id.into() });
        }
    }

    #[test]
    fn damaged_books_are_refused() {
        for bad in [r#"{"seq":1,"accounts":5}"#, "not json", r#"{"seq":1.5}"#, "[]"] {
            assert_eq!(Book::from_json(bad), Err(LoadError::Damaged), "{bad}");
        }
    }

    #[test]
    fn each_transfer_line_of_a_split_has_its_own_leg_kept_in_step() {
        let mut b = sample();
        let chk = b.accounts.iter().position(|a| a.id == "chk").unwrap();
        let bal = |b: &Book, id: &str| b.acct(id).unwrap().balance();
        let (sav0, visa0) = (bal(&b, "sav"), bal(&b, "visa"));
        let line = |cat: &str, memo: &str, amt: i64| Line { cat: cat.into(), memo: memo.into(), amt, link: None, extra: Map::new() };
        let id = b.next_id();
        b.accounts[chk].txns.push(Txn { id, date: "2026-12-10".into(), num: "".into(), payee: "Paycheck".into(), cat: "".into(),
            amt: 100000, clr: "".into(), hand: true, link: None, memo: "".into(),
            split: Some(vec![line("Income: Pension", "", 130000), line("Transfer: BofA Savings", "to savings", -20000),
                line("Transfer: BofA Visa", "", -10000)]), unrev: None, dl: None, bank: None, fitid: None, extra: Map::new() });
        b.sync_transfer(chk, id);
        assert_eq!((bal(&b, "sav"), bal(&b, "visa")), (sav0 + 20000, visa0 + 10000));
        let leg = b.acct("sav").unwrap().txns.iter().find(|t| t.memo == "to savings").unwrap().clone();
        assert_eq!((leg.cat.as_str(), leg.payee.as_str(), leg.date.as_str()), ("Transfer: BofA Checking", "Paycheck", "2026-12-10"));
        assert_eq!(b.split_of(&leg).map(|(_, t)| t.id), Some(id));

        // The savings line changes and the Visa line goes: its leg goes with it, and nothing else moves.
        let t = b.accounts[chk].txns.iter_mut().find(|t| t.id == id).unwrap();
        let was: Vec<String> = t.split.iter().flatten().filter_map(|l| l.link.clone()).collect();
        let ls = t.split.as_mut().unwrap();
        ls[1].amt = -25000;
        ls[0].amt = 125000;
        ls.pop();
        b.sync_transfer(chk, id);
        b.drop_legs(&was);
        assert_eq!((bal(&b, "sav"), bal(&b, "visa")), (sav0 + 25000, visa0));
        assert_eq!(b.acct("sav").unwrap().txns.iter().filter(|t| t.payee == "Paycheck").count(), 1, "updated, not made again");

        // A copy (Duplicate, autofill, a bill) gets legs of its own; the original keeps its leg.
        let mut copy = b.accounts[chk].txns.iter().find(|t| t.id == id).unwrap().clone();
        copy.id = b.next_id();
        let cid = copy.id;
        b.accounts[chk].txns.push(copy);
        b.sync_transfer(chk, cid);
        assert_eq!(bal(&b, "sav"), sav0 + 50000);
        assert!(b.split_of(&leg).is_some_and(|(_, t)| t.id == id));

        // Deleting the original (as the register does) takes only its own leg.
        let gone: Vec<String> = b.accounts[chk].txns.iter().find(|t| t.id == id).unwrap().split.iter().flatten().filter_map(|l| l.link.clone()).collect();
        b.accounts[chk].txns.retain(|t| t.id != id);
        b.drop_legs(&gone);
        assert_eq!(bal(&b, "sav"), sav0 + 25000);
    }

    #[test]
    fn transfers_follow_their_category() {
        let mut b = sample();
        let chk = b.accounts.iter().position(|a| a.id == "chk").unwrap();
        let id = b.next_id();
        let t = Txn { id, date: "2026-12-10".into(), num: "".into(), payee: "Move".into(), cat: "Transfer: BofA Savings".into(),
            amt: -5000, clr: "".into(), hand: true, link: None, memo: "".into(), split: None, unrev: None, dl: None,
            bank: None, fitid: None, extra: Map::new() };
        b.accounts[chk].txns.push(t);
        let before_sav = b.acct("sav").unwrap().balance();
        b.sync_transfer(chk, id);
        assert_eq!(b.acct("sav").unwrap().balance(), before_sav + 5000);
        b.accounts[chk].txns.iter_mut().find(|t| t.id == id).unwrap().cat = "Household".into();
        b.sync_transfer(chk, id);
        assert_eq!(b.acct("sav").unwrap().balance(), before_sav);
    }

    #[test]
    fn a_transfer_moved_to_another_account_takes_its_other_side_along() {
        use crate::controller::tests::{go, sample, with};
        use crate::controller::Intent;
        let mut s = sample();
        let n = |s: &crate::controller::Session, a: &str| s.book.acct(a).unwrap().txns.iter().filter(|t| t.payee == "Move it").count();
        go(&mut s, Intent::Edit { id: None });
        with(&mut s, Intent::SaveEdit, &[("edit.payee", "Move it"), ("edit.out", "10.00"), ("edit.cat", "Transfer: BofA Savings")]);
        assert_eq!((n(&s, "sav"), n(&s, "visa")), (1, 0));
        let id = s.ui.sel.unwrap();
        go(&mut s, Intent::Edit { id: Some(id) });
        with(&mut s, Intent::SaveEdit, &[("edit.cat", "Transfer: BofA Visa")]);
        assert_eq!((n(&s, "sav"), n(&s, "visa")), (0, 1));
        let t = s.cur().unwrap().txn(id).unwrap().clone();
        assert_eq!(s.book.find_linked(t.link.as_deref(), t.id).map(|(a, _)| s.book.accounts[a].id.as_str()), Some("visa"));
    }

    #[test]
    fn a_split_line_that_stops_being_a_transfer_takes_its_other_side_away() {
        use crate::controller::tests::{go, sample, with};
        use crate::controller::Intent;
        let mut s = sample();
        let legs = |s: &crate::controller::Session| s.book.acct("sav").unwrap().txns.iter().filter(|t| t.payee == "Paycheck").count();
        go(&mut s, Intent::Edit { id: None });
        with(&mut s, Intent::OpenSplit { id: None }, &[("edit.payee", "Paycheck"), ("edit.in", "500.00")]);
        with(&mut s, Intent::SplitDone, &[("split.0.cat", "Income: Pension"), ("split.0.amt", "300.00"),
            ("split.1.cat", "Transfer: BofA Savings"), ("split.1.amt", "200.00")]);
        go(&mut s, Intent::SaveEdit);
        assert_eq!(legs(&s), 1);
        let id = s.ui.sel.unwrap();
        go(&mut s, Intent::Edit { id: Some(id) });
        go(&mut s, Intent::OpenSplit { id: Some(id) });
        with(&mut s, Intent::SplitDone, &[("split.1.cat", "Gifts")]);
        go(&mut s, Intent::SaveEdit);
        assert_eq!(legs(&s), 0);
        assert!(s.book.find_linked(Some("no such link"), 0).is_none());
    }

    #[test]
    fn a_filter_the_register_doesnt_have_is_ignored() {
        let mut f = Filters::default();
        f.set("colour", "blue");
        assert!(!f.active());
    }
}
