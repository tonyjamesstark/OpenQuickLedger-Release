//! Staging rows -> the neutral model: what the user sees in Quicken 2017, in exact cents and ISO dates. Anything
//! whose meaning isn't verified on a real file yet is kept as found and counted in `Seen`, for the report.

use std::collections::{BTreeMap, HashMap};

use serde::Serialize;

use crate::staging::{Row, Staging, V};

#[derive(Debug, Serialize, PartialEq, Clone, Copy)]
pub enum Kind {
    Checking,
    Savings,
    Cash,
    Card,
    Asset,
    Debt,
    Investment,
    Other,
}

#[derive(Debug, Serialize, PartialEq, Clone, Copy)]
pub enum Status {
    Uncleared,
    Cleared,
    Reconciled,
}

#[derive(Debug, Serialize)]
pub struct Account {
    pub pk: i64,
    pub name: String,
    pub kind: Kind,
    /// Quicken's type name, e.g. CHECKING.
    pub type_name: String,
    pub active: bool,
    pub opening: i64,
    pub notes: String,
    pub acct_no: Option<String>,
    pub txns: Vec<Txn>,
}

#[derive(Debug, Serialize, Clone)]
pub struct Line {
    pub cat: String,
    pub memo: String,
    pub amt: i64,
    /// A transfer line: the other account's pk.
    pub transfer: Option<i64>,
    /// A transfer line whose entry names the other side's: that transaction's pk.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leg: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct Txn {
    pub pk: i64,
    pub date: String,
    pub num: String,
    pub payee: String,
    pub memo: String,
    pub amt: i64,
    pub status: Status,
    /// Category lines; one for a plain transaction, several for a split.
    pub lines: Vec<Line>,
    /// The other leg of a whole-transaction transfer: (account pk, transaction pk).
    pub pair: Option<(i64, i64)>,
}

#[derive(Debug, Serialize)]
pub struct Schedule {
    pub pk: i64,
    pub account: i64,
    pub payee: String,
    pub amt: i64,
    pub lines: Vec<Line>,
    /// The next date it is due.
    pub next: String,
    /// weekly, biweekly, monthly, quarterly, semiannual or yearly; None when the rule isn't one of those.
    pub repeat: Option<String>,
    pub rrule: String,
}

#[derive(Debug, Serialize, Default)]
pub struct Quicken {
    pub accounts: Vec<Account>,
    pub categories: Vec<String>,
    /// The categories Quicken files as income (ZTAG.ZTYPE 2; 1 is expense, 0 transfer and adjustment).
    pub income: Vec<String>,
    pub schedules: Vec<Schedule>,
}

/// What mapping found that the report must show: unverified values and things left out.
#[derive(Debug, Serialize, Default)]
pub struct Seen {
    /// (ZRECONCILESTATUS, ZUSERSTATUSOVERRIDE) -> count.
    pub statuses: BTreeMap<String, usize>,
    /// Account type name -> count.
    pub types: BTreeMap<String, usize>,
    /// Time of day (UTC, HH:MM) of transaction dates -> count.
    pub times: BTreeMap<String, usize>,
    pub deleted: usize,
    pub no_account: usize,
    pub investment: usize,
    /// Transactions whose posted and entered dates differ (the posted one is used).
    pub posted_differs: usize,
    /// Amounts with a part smaller than a cent, rounded: (where, as stored).
    pub sub_cent: Vec<(String, String)>,
    /// Transfers whose other leg wasn't found: (account, date, amount).
    pub unpaired: Vec<(String, String, i64)>,
    /// Amounts that aren't a number (binary or text), read as 0: (where, as stored).
    pub unreadable: Vec<(String, String)>,
    pub rrules: Vec<String>,
    pub reconcile_info: usize,
}

/// Seconds since 2001-01-01 UTC -> the date. Quicken 2017 stores a date at 12:00 UTC on that day (seen in a file it
/// wrote, 2026-12-14). Shifting by 11 hours before taking the day also reads local midnight as that day, from UTC-11
/// to UTC+10, in case some versions store that.
pub fn date(secs: f64) -> String {
    let days = ((secs + 39_600.0) / 86_400.0).floor() as i64 + 11_323;
    civil(days)
}

fn time_of_day(secs: f64) -> String {
    let s = secs.rem_euclid(86_400.0) as i64;
    format!("{:02}:{:02}", s / 3600, s % 3600 / 60)
}

/// Days since 1970-01-01 -> YYYY-MM-DD (Howard Hinnant's algorithm).
fn civil(z: i64) -> String {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// A stored Decimal -> cents, rounding half away from zero, and whether anything below a cent was dropped.
pub fn cents(v: &V) -> Option<(i64, bool)> {
    let text = match v {
        V::Null => return None,
        V::Int(i) => return i.checked_mul(100).map(|c| (c, false)),
        V::Real(f) => format!("{f}"),
        V::Text(t) => t.trim().to_string(),
        V::Blob(_) => return None,
    };
    let (neg, body) = match text.strip_prefix('-') {
        Some(b) => (true, b),
        None => (false, text.strip_prefix('+').unwrap_or(&text)),
    };
    let (whole, frac) = body.split_once('.').unwrap_or((body, ""));
    if whole.is_empty() && frac.is_empty() || !(whole.bytes().chain(frac.bytes()).all(|b| b.is_ascii_digit())) {
        return None;
    }
    let w: i64 = if whole.is_empty() { 0 } else { whole.parse().ok()? };
    let digits: Vec<i64> = frac.bytes().map(|b| i64::from(b - b'0')).collect();
    let d = |i: usize| digits.get(i).copied().unwrap_or(0);
    let mut c = w.checked_mul(100)?.checked_add(d(0) * 10 + d(1))?;
    let rest = &digits[digits.len().min(2)..];
    let dropped = rest.iter().any(|&x| x != 0);
    // Binary floats store 0.29 as 0.28999999999999998: treat a run of nines as the next cent, not a sub-cent part.
    let nines = rest.len() >= 6 && rest.iter().take(6).all(|&x| x == 9);
    if rest.first().is_some_and(|&x| x >= 5) {
        c = c.checked_add(1)?;
    }
    let zeros = rest.len() >= 6 && rest.iter().take(6).all(|&x| x == 0);
    Some((if neg { -c } else { c }, dropped && !nines && !zeros))
}

pub fn kind(type_names: &[String]) -> Kind {
    for t in type_names {
        return match t.as_str() {
            "CHECKING" | "MONEYMRKT" => Kind::Checking,
            "SAVINGS" => Kind::Savings,
            "CASH" => Kind::Cash,
            "CREDITCARD" | "CREDITLINE" => Kind::Card,
            "ASSET" | "HOUSE" | "VEHICLE" => Kind::Asset,
            "LIABILITY" | "LOAN" | "MORTGAGE" | "HOMEEQUITY" => Kind::Debt,
            n if n.starts_with("BROKERAGE") || n.starts_with("RETIREMENT") || n.contains("401K") || n.contains("IRA") => Kind::Investment,
            _ => continue,
        };
    }
    Kind::Other
}

struct Ctx<'a> {
    st: &'a Staging,
    seen: Seen,
    /// CategoryTag pk -> "Parent: Child".
    cats: HashMap<i64, String>,
    /// Transaction pk -> its live entries.
    entries: HashMap<i64, Vec<Row<'a>>>,
}

impl<'a> Ctx<'a> {
    fn money(&mut self, v: &V, at: impl FnOnce() -> String) -> i64 {
        match cents(v) {
            Some((c, dropped)) => {
                if dropped {
                    let raw = match v { V::Real(f) => format!("{f}"), V::Text(t) => t.clone(), _ => String::new() };
                    self.seen.sub_cent.push((at(), raw));
                }
                c
            }
            None => {
                let raw = match v {
                    V::Null => return 0,
                    V::Text(t) => t.clone(),
                    V::Blob(b) => format!("{} bytes of binary", b.len()),
                    V::Int(i) => i.to_string(),
                    V::Real(f) => format!("{f}"),
                };
                self.seen.unreadable.push((at(), raw));
                0
            }
        }
    }

    fn cat_path(&self, pk: i64) -> String {
        let mut names = vec![];
        let mut at = Some(pk);
        while let Some(p) = at.filter(|_| names.len() < 16) {
            let Some(r) = self.st.by_pk("ZTAG", p) else { break };
            names.push(r.text("ZNAME"));
            at = r.get("ZPARENTCATEGORY").int();
        }
        names.reverse();
        names.join(": ")
    }

    fn lines(&mut self, txn: i64, where_: &str) -> Vec<(Line, Row<'a>)> {
        let mut entries = self.entries.get(&txn).cloned().unwrap_or_default();
        entries.sort_by_key(|e| (e.get("ZSEQUENCENUMBER").int().unwrap_or(0), e.pk()));
        entries.into_iter().map(|e| {
            let amt = self.money(e.get("ZAMOUNT"), || format!("{where_}, split line"));
            let cat = e.get("ZCATEGORYTAG").int().and_then(|c| self.cats.get(&c).cloned()).unwrap_or_default();
            (Line { cat, memo: e.text("ZNOTE"), amt, transfer: None, leg: None }, e)
        }).collect()
    }
}

pub fn map(st: &Staging) -> (Quicken, Seen) {
    let mut entries: HashMap<i64, Vec<Row>> = HashMap::new();
    for e in st.rows("ZCASHFLOWTRANSACTIONENTRY").filter(|e| e.get("ZDELETIONCOUNT").int().unwrap_or(0) == 0) {
        if let Some(p) = e.get("ZPARENT").int() {
            entries.entry(p).or_default().push(e);
        }
    }
    let mut patterns: HashMap<i64, String> = HashMap::new();
    for s in st.rows("ZSCHEDULEENTRY").filter(|s| s.get("ZDELETIONCOUNT").int().unwrap_or(0) == 0) {
        if let Some(t) = s.get("ZTRANSACTION").int() {
            patterns.entry(t).or_insert_with(|| s.text("ZPATTERN"));
        }
    }
    let mut cx = Ctx { st, seen: Seen::default(), cats: HashMap::new(), entries };
    let cat_pks: Vec<i64> = st.rows("ZTAG").filter(|r| st.is_a(st.entity_of(r), "CategoryTag")
        && r.get("ZDELETIONCOUNT").int().unwrap_or(0) == 0).map(|r| r.pk()).collect();
    for pk in &cat_pks {
        let path = cx.cat_path(*pk);
        cx.cats.insert(*pk, path);
    }
    let mut categories: Vec<String> = cx.cats.values().filter(|c| !c.is_empty()).cloned().collect();
    categories.sort();
    categories.dedup();
    let mut income: Vec<String> = cat_pks.iter().filter(|pk| st.by_pk("ZTAG", **pk).and_then(|r| r.get("ZTYPE").int()) == Some(2))
        .filter_map(|pk| cx.cats.get(pk).filter(|c| !c.is_empty()).cloned()).collect();
    income.sort();
    income.dedup();

    let mut accounts = vec![];
    let mut openings: HashMap<i64, i64> = HashMap::new();
    for a in st.rows("ZACCOUNT") {
        if a.get("ZDELETIONCOUNT").int().unwrap_or(0) > 0 {
            cx.seen.deleted += 1;
            continue;
        }
        let mut types = vec![];
        let mut t = a.get("ZTYPE").int();
        while let Some(p) = t.filter(|_| types.len() < 8) {
            let Some(r) = st.by_pk("ZACCOUNTTYPE", p) else { break };
            types.push(r.text("ZNAME").to_ascii_uppercase());
            t = r.get("ZPARENT").int();
        }
        let type_name = types.first().cloned().unwrap_or_default();
        *cx.seen.types.entry(type_name.clone()).or_default() += 1;
        if let Some(o) = a.get("ZOPENINGBALANCEPLACEHOLDER").int() {
            openings.insert(o, a.pk());
        }
        if !a.get("ZRECONCILEINFO").is_null() {
            cx.seen.reconcile_info += 1;
        }
        let no = a.text("ZONLINEBANKINGACCOUNTNUMBER");
        accounts.push(Account {
            pk: a.pk(), name: a.text("ZNAME"), kind: kind(&types), type_name, active: a.get("ZACTIVE").int() != Some(0),
            opening: 0, notes: a.text("ZNOTES"), acct_no: (!no.is_empty()).then_some(no), txns: vec![],
        });
    }
    let acct_index: HashMap<i64, usize> = accounts.iter().enumerate().map(|(i, a)| (a.pk, i)).collect();

    // Entry ZQUICKENID -> (account pk, transaction pk), for transfers that name their other side's entry.
    let mut entry_owner: HashMap<i64, (i64, i64)> = HashMap::new();
    let txn_rows: Vec<Row> = st.rows("ZTRANSACTION").collect();
    for e in st.rows("ZCASHFLOWTRANSACTIONENTRY") {
        if let (Some(q), Some(p)) = (e.get("ZQUICKENID").int(), e.get("ZPARENT").int()) {
            if let Some(acct) = st.by_pk("ZTRANSACTION", p).and_then(|t| t.get("ZACCOUNT").int()) {
                entry_owner.insert(q, (acct, p));
            }
        }
    }

    let mut schedules = vec![];
    for t in &txn_rows {
        let ent = st.entity_of(t);
        if t.get("ZDELETIONCOUNT").int().unwrap_or(0) > 0 {
            cx.seen.deleted += 1;
            continue;
        }
        let Some(&ai) = t.get("ZACCOUNT").int().and_then(|a| acct_index.get(&a)) else {
            cx.seen.no_account += 1;
            continue;
        };
        if st.is_a(ent, "InvestmentTransaction") {
            cx.seen.investment += 1;
            continue;
        }
        let entered = t.get("ZENTEREDDATE").real();
        let posted = t.get("ZPOSTEDDATE").real();
        let when = posted.or(entered).unwrap_or(0.0);
        let d = date(when);
        let acct_name = accounts[ai].name.clone();
        let where_ = format!("{acct_name}, {d}");
        let amt = cx.money(t.get("ZAMOUNT"), || where_.clone());
        let payee = t.get("ZUSERPAYEE").int().and_then(|p| st.by_pk("ZUSERPAYEE", p)).map(|p| p.text("ZNAME")).unwrap_or_default();
        let mut lines = cx.lines(t.pk(), &where_);
        // Transfer lines: the other account, from the entry's ZTRANSFER (the other side's entry), else the
        // transaction's target or send account.
        let own = accounts[ai].pk;
        let target = [t.get("ZTARGETACCOUNT").int(), t.get("ZSENDACCOUNT").int()].into_iter().flatten().find(|&x| x != own);
        let mut pair = None;
        for (l, e) in &mut lines {
            let other = e.get("ZTRANSFER").text().and_then(|x| x.trim().parse::<i64>().ok()).and_then(|q| entry_owner.get(&q))
                .filter(|(acct, _)| *acct != own);
            if let Some(&(acct, txn)) = other {
                l.transfer = Some(acct);
                l.leg = Some(txn);
                pair = Some((acct, txn));
            }
        }
        if lines.is_empty() {
            lines.push((Line { cat: String::new(), memo: String::new(), amt, transfer: None, leg: None }, *t));
        }
        if lines.len() == 1 && lines[0].0.transfer.is_none() {
            if let Some(x) = target {
                lines[0].0.transfer = Some(x);
            }
        }
        let lines: Vec<Line> = lines.into_iter().map(|(l, _)| l).collect();
        if st.is_a(ent, "SmartCashFlowTransaction") {
            let rrule = patterns.get(&t.pk()).cloned().unwrap_or_default();
            let repeat = crate::rrule::repeat(&rrule);
            if repeat.is_none() {
                cx.seen.rrules.push(rrule.clone());
            }
            schedules.push(Schedule { pk: t.pk(), account: own, payee, amt, lines, next: d, repeat, rrule });
            continue;
        }
        if let Some(&acct) = openings.get(&t.pk()) {
            if acct == own {
                accounts[ai].opening = amt;
                continue;
            }
        }
        if let (Some(e), Some(p)) = (entered, posted) {
            if date(e) != date(p) {
                cx.seen.posted_differs += 1;
            }
        }
        *cx.seen.times.entry(time_of_day(when)).or_default() += 1;
        let rs = t.get("ZRECONCILESTATUS").int().unwrap_or(0);
        let over = t.get("ZUSERSTATUSOVERRIDE").int();
        *cx.seen.statuses.entry(format!("{rs}/{}", over.map(|o| o.to_string()).unwrap_or_else(|| "-".into()))).or_default() += 1;
        // ponytail: the code meanings are assumed until his file shows them (02 §7); the report lists what it saw.
        let status = match rs {
            2 => Status::Reconciled,
            1 => Status::Cleared,
            _ => Status::Uncleared,
        };
        if lines.len() == 1 && lines[0].transfer.is_some() && pair.is_none() {
            pair = lines[0].transfer.map(|a| (a, 0));
        }
        accounts[ai].txns.push(Txn { pk: t.pk(), date: d, num: t.text("ZCHECKNUMBER"), payee, memo: t.text("ZNOTE"), amt,
            status, lines, pair });
    }

    // Transfers known only by the other account: find the leg there with the opposite amount, nearest date.
    let index: HashMap<i64, usize> = accounts.iter().enumerate().map(|(i, a)| (a.pk, i)).collect();
    let mut fixes = vec![];
    for (ai, a) in accounts.iter().enumerate() {
        for (ti, t) in a.txns.iter().enumerate() {
            let Some((other, 0)) = t.pair else { continue };
            let Some(&oi) = index.get(&other) else { continue };
            let found = accounts[oi].txns.iter().filter(|o| o.amt == -t.amt && o.lines.len() == 1
                && o.lines[0].transfer == Some(a.pk)).min_by_key(|o| (o.date.as_str() != t.date.as_str(), o.pk));
            fixes.push((ai, ti, found.map(|o| o.pk)));
        }
    }
    for (ai, ti, found) in fixes {
        let t = &mut accounts[ai].txns[ti];
        match found {
            Some(pk) => t.pair = t.pair.map(|(a, _)| (a, pk)),
            None => {
                let name = accounts[ai].name.clone();
                let t = &accounts[ai].txns[ti];
                cx.seen.unpaired.push((name, t.date.clone(), t.amt));
            }
        }
    }
    for a in &mut accounts {
        a.txns.sort_by(|x, y| x.date.cmp(&y.date).then(x.pk.cmp(&y.pk)));
    }
    (Quicken { accounts, categories, income, schedules }, cx.seen)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_read_as_quicken_stores_them() {
        assert_eq!(date(818_942_400.0), "2026-12-14", "12:00 UTC, as Quicken 2017 wrote 12/14/26");
        assert_eq!(date(0.0), "2001-01-01");
        assert_eq!(date(818_553_600.0), "2026-12-10");
        assert_eq!(date(818_553_600.0 + 10.0 * 3600.0), "2026-12-10", "Hawaii midnight");
        assert_eq!(date(818_553_600.0 - 10.0 * 3600.0), "2026-12-10", "Sydney midnight");
        assert_eq!(date(818_553_600.0 + 5.0 * 3600.0), "2026-12-10", "US Eastern midnight");
        assert_eq!(date(818_553_600.0 - 3600.0), "2026-12-10", "Central European midnight");
        assert_eq!(date(-86_400.0), "2000-12-31");
    }

    #[test]
    fn decimals_become_exact_cents() {
        let c = |v: V| cents(&v);
        assert_eq!(c(V::Real(-68.4)), Some((-6840, false)));
        assert_eq!(c(V::Real(0.1 + 0.2)), Some((30, false)));
        assert_eq!(c(V::Real(0.28999999999999998)), Some((29, false)));
        assert_eq!(c(V::Text("1612.88".into())), Some((161_288, false)));
        assert_eq!(c(V::Text("-0.005".into())), Some((-1, true)));
        assert_eq!(c(V::Text("12.341".into())), Some((1234, true)));
        assert_eq!(c(V::Int(25)), Some((2500, false)));
        assert_eq!(c(V::Text("abc".into())), None);
        assert_eq!(c(V::Null), None);
    }

    #[test]
    fn an_account_type_is_found_down_its_parents_and_unknown_ones_are_other() {
        let k = |t: &[&str]| kind(&t.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(k(&["BROKERAGE"]), Kind::Investment);
        assert_eq!(k(&["RETIREMENT ACCOUNT"]), Kind::Investment);
        assert_eq!(k(&["ROLLOVER IRA"]), Kind::Investment);
        assert_eq!(k(&["MY 401K"]), Kind::Investment);
        assert_eq!(k(&["SOMETHING NEW", "SAVINGS"]), Kind::Savings, "the parent type decides when the child is unknown");
        assert_eq!(k(&["SOMETHING NEW"]), Kind::Other);
        assert_eq!(k(&[]), Kind::Other);
    }

    #[test]
    fn an_amount_stored_as_binary_has_no_cents() {
        assert_eq!(cents(&V::Blob(vec![1, 2])), None);
    }
}
