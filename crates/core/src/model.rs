//! The book: everything the user has entered, and the money rules on it. Saved as one JSON document (version 1,
//! the same shape the first JavaScript app wrote). Fields a type doesn't name yet are kept in `extra`, so a
//! file always round-trips whole. The encrypted store (`crates/store`) keeps it as one document.

use std::collections::BTreeMap;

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
    /// Quicken IDs of bills finished here (paid or skipped for the last time), so the Quicken file doesn't bring them
    /// back as due. A bill deleted by hand isn't listed: that one comes back.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ended_bills: Vec<String>,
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
    /// Quicken's lasting ID for it, when it came from a Quicken file.
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "quickenId")]
    pub qid: Option<String>,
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

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Txn {
    pub id: i64,
    pub date: String,
    #[serde(default)]
    pub num: String,
    pub payee: String,
    #[serde(default)]
    pub cat: String,
    pub amt: i64,
    #[serde(default)]
    pub clr: Clr,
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
    /// Quicken's lasting ID for it, when it came from a Quicken file.
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "quickenId")]
    pub qid: Option<String>,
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
    /// Quicken's lasting ID for it, when it came from a Quicken file.
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "quickenId")]
    pub qid: Option<String>,
    /// The day of the month it falls on, kept when a short month moves it earlier (Jan 31, Feb 28, Mar 31).
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "anchorDay")]
    pub anchor: Option<u32>,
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

pub const DEFAULT_CATEGORIES: [&str; 27] = [
    "Auto: Fuel",
    "Auto: Insurance",
    "Auto: Service",
    "Bank Fees",
    "Cash",
    "Clothing",
    "Dining",
    "Entertainment",
    "Gifts: Charity",
    "Gifts: Family",
    "Groceries",
    "Home Repair",
    "Household",
    "Income: Interest",
    "Income: Other",
    "Income: Pension",
    "Income: Social Security",
    "Insurance",
    "Interest Paid",
    "Medical",
    "Mortgage Interest",
    "Taxes",
    "Travel",
    "Utilities: Electric",
    "Utilities: Gas",
    "Utilities: Phone",
    "Utilities: Water",
];

impl Default for Book {
    fn default() -> Self {
        let group = |id: &str, name: &str, chip: &str| Group {
            id: id.into(),
            name: name.into(),
            chip: chip.into(),
            extra: Map::new(),
        };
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
            ended_bills: vec![],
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
        let mut b: Book = serde_json::from_str(text).map_err(|_| LoadError::Damaged)?;
        b.extra.remove("quickenSeen");
        if b.sound() {
            Ok(b)
        } else {
            Err(LoadError::Damaged)
        }
    }

    fn sound(&self) -> bool {
        let amt = |c: i64| c != i64::MIN;
        let lines = |l: &Option<Vec<Line>>| l.iter().flatten().all(|l| amt(l.amt));
        self.accounts
            .iter()
            .all(|a| amt(a.opening) && a.txns.iter().all(|t| is_iso(&t.date) && amt(t.amt) && lines(&t.split)))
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

    /// Puts `t` into account `ai`, in place of the transaction with its id when there is one. Its transfer legs follow
    /// it, the legs of split lines it no longer has go, and the account stays in date order.
    pub fn put_txn(&mut self, ai: usize, t: Txn) {
        debug_assert_eq!(self.txn_problem(&t, &self.accounts[ai].id), None, "callers check txn_problem first");
        let id = t.id;
        let txns = &mut self.accounts[ai].txns;
        let was = match txns.iter_mut().find(|x| x.id == id) {
            Some(x) => {
                let was = x.split.iter().flatten().filter_map(|l| l.link.clone()).collect();
                *x = t;
                was
            }
            None => {
                txns.push(t);
                vec![]
            }
        };
        self.sync_transfer(ai, id);
        self.drop_legs(&was);
        self.accounts[ai].sort_txns();
        debug_assert_eq!(self.bad_links(), Vec::<String>::new());
    }

    /// Each transfer link that doesn't join exactly two transactions, or one split line and its one leg.
    pub fn bad_links(&self) -> Vec<String> {
        let mut n: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
        for t in self.accounts.iter().flat_map(|a| &a.txns) {
            if let Some(l) = &t.link {
                n.entry(l).or_default().0 += 1;
            }
            for l in t.split.iter().flatten().filter_map(|l| l.link.as_deref()) {
                n.entry(l).or_default().1 += 1;
            }
        }
        n.into_iter().filter(|(_, c)| !matches!(c, (2, 0) | (1, 1))).map(|(l, _)| l.to_string()).collect()
    }

    /// What is wrong with `cat` as the category of a transaction in account `acct`, when it names a transfer: there is
    /// no other account by that name, or it is closed.
    pub fn xfer_problem(&self, cat: &str, acct: &str) -> Option<String> {
        let name = xfer_target(cat)?;
        match self.acct_by_name(name) {
            Some(t) if t.id != acct && t.closed => {
                Some(format!("{} is closed. Reopen it first, or choose another account.", t.name))
            }
            Some(t) if t.id != acct => None,
            _ => Some(format!("There is no other account called “{name}”. Choose one from the list.")),
        }
    }

    /// What is wrong with `t`'s transfers as a transaction in account `acct`: [`Book::xfer_problem`] of its category,
    /// or of each split line.
    pub fn txn_problem(&self, t: &Txn, acct: &str) -> Option<String> {
        match &t.split {
            None => self.xfer_problem(&t.cat, acct),
            Some(ls) => ls.iter().find_map(|l| self.xfer_problem(&l.cat, acct)),
        }
    }

    /// Keeps a transfer's other legs in step with `txn_id` in account `ai`: for a plain transaction, the one leg its
    /// "Transfer: <account>" category names; for a split, one leg per transfer line. Legs are made, moved, updated,
    /// or removed when nothing names them any more.
    pub fn sync_transfer(&mut self, ai: usize, txn_id: i64) {
        let Some(t) = self.accounts[ai].txns.iter().find(|t| t.id == txn_id).cloned() else { return };
        let from = format!("Transfer: {}", self.accounts[ai].name);
        let target = |b: &Book, cat: &str| {
            xfer_target(cat).and_then(|n| b.accounts.iter().position(|a| a.name == n)).filter(|&x| x != ai)
        };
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
                self.put_leg(
                    to,
                    other,
                    Leg { link, date: &t.date, payee: &t.payee, amt: -t.amt, cat: &from, memo: None, hand: t.hand },
                );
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
                    self.put_leg(
                        to,
                        leg,
                        Leg {
                            link: link.clone(),
                            date: &t.date,
                            payee: &t.payee,
                            amt: -l.amt,
                            cat: &from,
                            memo: Some(&l.memo),
                            hand: t.hand,
                        },
                    );
                    Some(link)
                }
            };
            if let Some(line) = self.accounts[ai]
                .txns
                .iter_mut()
                .find(|t| t.id == txn_id)
                .and_then(|t| t.split.as_mut())
                .and_then(|ls| ls.get_mut(k))
            {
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
        self.accounts.iter().enumerate().find_map(|(ai, a)| {
            a.txns.iter().find(|t| t.split.iter().flatten().any(|l| l.link.as_deref() == Some(lk))).map(|t| (ai, t))
        })
    }

    /// Whether a split line of a transaction other than `not_id` carries `link` (a copy made by Duplicate,
    /// autofill or a bill, whose leg belongs to the original).
    fn line_elsewhere(&self, link: &str, not_id: i64) -> bool {
        self.accounts
            .iter()
            .flat_map(|a| &a.txns)
            .filter(|t| t.id != not_id)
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
                self.accounts[to].txns.push(Txn {
                    qid: None,
                    id,
                    date: leg.date.to_string(),
                    num: String::new(),
                    payee: leg.payee.to_string(),
                    cat: leg.cat.to_string(),
                    amt: leg.amt,
                    clr: Clr::No,
                    hand: leg.hand,
                    link: Some(leg.link),
                    memo: leg.memo.unwrap_or_default().to_string(),
                    split: None,
                    unrev: None,
                    dl: None,
                    bank: None,
                    fitid: None,
                    extra: Map::new(),
                });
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

/// "Transfer: Acme Visa" -> "Acme Visa".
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
        total(std::iter::once(self.opening).chain(self.txns.iter().filter(|t| t.clr != Clr::No).map(|t| t.amt)))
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
    /// The transfer links it holds: its own, then its split lines'.
    pub fn links(&self) -> impl Iterator<Item = &String> {
        self.link.iter().chain(self.split.iter().flatten().filter_map(|l| l.link.as_ref()))
    }

    pub fn cat_text(&self) -> String {
        match &self.split {
            Some(s) => format!("Split ({})", s.len()),
            None => self.cat.clone(),
        }
    }
}

/// Saved as "" (not cleared), "c" (cleared) or "R" (reconciled). Anything else reads as not cleared.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
#[serde(from = "String", into = "&'static str")]
pub enum Clr {
    #[default]
    No,
    Cleared,
    Reconciled,
}

impl Clr {
    pub fn code(self) -> &'static str {
        match self {
            Clr::No => "",
            Clr::Cleared => "c",
            Clr::Reconciled => "R",
        }
    }
}

impl From<String> for Clr {
    fn from(s: String) -> Self {
        match s.as_str() {
            "c" => Clr::Cleared,
            "R" => Clr::Reconciled,
            _ => Clr::No,
        }
    }
}

impl From<Clr> for &'static str {
    fn from(c: Clr) -> Self {
        c.code()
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
            "unc" => t.clr == Clr::No,
            "clr" => t.clr == Clr::Cleared,
            "rec" => t.clr == Clr::Reconciled,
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
        let mut hay = vec![
            t.payee.clone(),
            t.cat_text(),
            t.num.clone(),
            t.memo.clone(),
            m(t.amt.abs()),
            format!("{}.{:02}", t.amt.abs() / 100, t.amt.abs() % 100),
        ];
        for l in t.split.iter().flatten() {
            hay.push(l.cat.clone());
            hay.push(l.memo.clone());
        }
        hay.join(" ").to_lowercase().contains(q.trim_start_matches('$'))
    }
}

#[cfg(test)]
pub(crate) mod tests;
