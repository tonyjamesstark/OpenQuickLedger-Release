//! Reports: the list, five reports with date and account pickers, drill-down from a summary to its
//! transactions, and printing. Transfers between accounts are neither income nor spending.

use crate::bills::add_months;
use crate::controller::{Intent, Request, Session, View};
use crate::format::{add_days, date_key, day_name, esc, fmt_date, mdy, money, month_name, parse_date, total, ymd};
use crate::model::{is_xfer, Account, Txn};

const REPORTS: [(&str, &str, &str); 5] = [
    ("cat", "Category Summary", "Where the money went, grouped by category."),
    ("payee", "Payee Summary", "Who the money went to."),
    ("incexp", "Income vs. Expense", "Money in and money out, month by month."),
    ("worth", "Net Worth Over Time", "What you own minus what you owe, at each month’s end."),
    ("txns", "Transaction Detail", "Every transaction in the date range, with a total."),
];
const RANGES: [(&str, &str); 6] = [("month", "This Month"), ("lastmonth", "Last Month"), ("year", "This Year"),
    ("lastyear", "Last Year"), ("last12", "Last 12 Months"), ("custom", "Custom Dates…")];

/// What the Reports screen shows. Kept while the user goes elsewhere and comes back.
pub struct Rep {
    /// The open report, or None for the list.
    pub id: Option<String>,
    pub range: String,
    pub from: String,
    pub to: String,
    /// "all", "g:<group id>" or an account id.
    pub accts: String,
    /// (kind: "parent" | "cat" | "payee", value): the transactions behind one line of a summary.
    pub drill: Option<(String, String)>,
    pub err: String,
}

impl Default for Rep {
    fn default() -> Self {
        Rep { id: None, range: "year".into(), from: String::new(), to: String::new(), accts: "all".into(), drill: None, err: String::new() }
    }
}

/* ---------- controller ---------- */

fn open(s: &mut Session, id: &str) {
    if !REPORTS.iter().any(|r| r.0 == id) {
        return;
    }
    let r = &mut s.ui.rep;
    r.id = Some(id.into());
    r.drill = None;
    r.err.clear();
    s.ui.view = View::Reports;
    s.ui.msg = None;
    s.focus("[data-rep-list]", false);
}

/// Menu items: rep-<id> opens that report; print prints the open one.
pub fn command(s: &mut Session, id: &str) -> bool {
    if let Some(r) = id.strip_prefix("rep-") {
        open(s, r);
        return true;
    }
    if id == "print" {
        if s.ui.view == View::Reports && s.ui.rep.id.is_some() {
            s.reply().print = true;
        } else {
            s.say_plain("Open a report first, then print it.");
        }
        return true;
    }
    false
}

pub fn handle(s: &mut Session, i: &Intent, req: &Request) -> bool {
    match i {
        Intent::RepOpen { id } => open(s, id),
        Intent::RepList => {
            s.ui.rep.id = None;
            s.ui.rep.drill = None;
            s.focus("[data-rep-open]", false);
        }
        Intent::RepBack => {
            if let Some((_, v)) = s.ui.rep.drill.take() {
                s.focus(&format!("[data-drill][data-value=\"{}\"]", v.replace('\\', "\\\\").replace('"', "\\\"")), false);
            }
        }
        Intent::RepDrill { kind, value } => {
            s.ui.rep.drill = Some((kind.clone(), value.clone()));
            s.focus("[data-rep-back]", false);
        }
        Intent::RepPrint => s.reply().print = true,
        Intent::RepSet { key } => {
            let v = req.fields.get(&format!("rep.{key}")).cloned().unwrap_or_default();
            set(s, key, &v);
        }
        Intent::DateKey { key, field } if field.starts_with("rep.") => {
            let cur = req.fields.get(field).and_then(|v| parse_date(v, &s.today)).unwrap_or_else(|| s.today.clone());
            if let Some(d) = date_key(key, &cur, &s.today) {
                s.reply().values.insert(field.clone(), mdy(&d));
                set(s, &field[4..], &mdy(&d));
            }
        }
        _ => return false,
    }
    true
}

fn set(s: &mut Session, key: &str, v: &str) {
    let today = s.today.clone();
    let (from, to) = range(&s.ui.rep, &today);
    let r = &mut s.ui.rep;
    r.err.clear();
    match key {
        "range" => {
            if v == "custom" {
                (r.from, r.to) = (from, to);
            }
            if RANGES.iter().any(|x| x.0 == v) {
                r.range = v.into();
            }
        }
        "accts" => r.accts = v.into(),
        "from" | "to" => match parse_date(v, &today) {
            None => r.err = "Type the date as month/day/year, for example 1/1/2026.".into(),
            Some(d) if (key == "from" && d > r.to) || (key == "to" && d < r.from) =>
                r.err = "The From date is after the To date. Type an earlier From date or a later To date.".into(),
            Some(d) => if key == "from" { r.from = d } else { r.to = d },
        },
        _ => return,
    }
    s.focus(&format!("[name=\"rep.{key}\"]"), false);
}

/* ---------- the numbers ---------- */

fn month_start(d: &str) -> String {
    format!("{}01", &d[..8])
}

fn month_end(d: &str) -> String {
    add_days(&add_months(&month_start(d), 1), -1)
}

fn range(r: &Rep, t: &str) -> (String, String) {
    let y = ymd(t).0;
    let lm = add_months(&month_start(t), -1);
    match r.range.as_str() {
        "month" => (month_start(t), t.into()),
        "lastmonth" => (lm.clone(), month_end(&lm)),
        "lastyear" => (format!("{}-01-01", y - 1), format!("{}-12-31", y - 1)),
        "last12" => (add_months(&month_start(t), -12), add_days(&month_start(t), -1)),
        "custom" => (if r.from.is_empty() { format!("{y}-01-01") } else { r.from.clone() },
            if r.to.is_empty() { t.into() } else { r.to.clone() }),
        _ => (format!("{y}-01-01"), t.into()),
    }
}

fn range_text((a, b): &(String, String)) -> String {
    let md = |d: &str| { let (_, m, dd) = ymd(d); format!("{} {dd}", month_name(m)) };
    let (ya, yb) = (ymd(a).0, ymd(b).0);
    if ya == yb { format!("{} – {}, {yb}", md(a), md(b)) } else { format!("{}, {ya} – {}, {yb}", md(a), md(b)) }
}

fn accounts<'a>(s: &'a Session) -> Vec<&'a Account> {
    let k = s.ui.rep.accts.as_str();
    s.book.accounts.iter().filter(|a| k == "all" || k.strip_prefix("g:").map_or(a.id == k, |g| a.group == g)).collect()
}

fn accts_text(s: &Session) -> String {
    let k = s.ui.rep.accts.as_str();
    if k == "all" {
        return "All accounts".into();
    }
    match k.strip_prefix("g:") {
        Some(g) => format!("{} accounts", s.book.groups.iter().find(|x| x.id == g).map_or(g, |x| x.name.as_str())),
        None => s.book.acct(k).map(|a| a.name.clone()).unwrap_or_default(),
    }
}

/// One category line: a split gives one per split line.
struct Ln<'a> {
    t: &'a Txn,
    a: &'a Account,
    cat: String,
    amt: i64,
    inc: bool,
}

impl Ln<'_> {
    fn income(&self) -> bool {
        self.inc
    }
}

/// Income: a category Quicken filed as income, a name starting "Income", or money in with no real category.
fn is_income(cat: &str, amt: i64, income: &[String]) -> bool {
    let rest = cat.strip_prefix("Income");
    income.iter().any(|c| c == cat) || rest.is_some_and(|r| !r.starts_with(|c: char| c.is_alphanumeric() || c == '_'))
        || (matches!(cat, "No category" | "Uncategorized") && amt > 0)
}

fn lines<'a>((from, to): &(String, String), accts: &[&'a Account], income: &[String]) -> Vec<Ln<'a>> {
    let mut out = vec![];
    for a in accts {
        for t in &a.txns {
            if t.date < *from || t.date > *to {
                continue;
            }
            let parts: Vec<(&str, i64)> = match &t.split {
                Some(ls) => ls.iter().map(|l| (l.cat.as_str(), l.amt)).collect(),
                None => vec![(t.cat.as_str(), t.amt)],
            };
            for (cat, amt) in parts {
                if is_xfer(cat) {
                    continue;
                }
                let cat = if cat.is_empty() { "No category" } else { cat };
                out.push(Ln { t, a, cat: cat.into(), amt, inc: is_income(cat, amt, income) });
            }
        }
    }
    out
}

fn parent_of(cat: &str) -> &str {
    cat.split(':').next().unwrap().trim()
}

/// Spending by key, largest first, in first-seen order among equals.
fn sum_by<'a>(ls: impl Iterator<Item = &'a Ln<'a>>, key: impl Fn(&Ln) -> String) -> Vec<(String, i64)> {
    let mut v: Vec<(String, i64)> = vec![];
    for l in ls {
        let k = key(l);
        match v.iter_mut().find(|x| x.0 == k) {
            Some(x) => x.1 = total([x.1, -l.amt]),
            None => v.push((k, -l.amt)),
        }
    }
    v.retain(|x| x.1 != 0);
    v.sort_by(|a, b| b.1.cmp(&a.1));
    v
}

/* ---------- views ---------- */

struct Body {
    head: String,
    html: String,
}

fn on(i: &Intent) -> String {
    format!(" data-intent=\"{}\"", esc(&serde_json::to_string(i).unwrap()))
}

fn change(key: &str) -> String {
    format!(" data-change-intent=\"{}\"", esc(&serde_json::to_string(&Intent::RepSet { key: key.into() }).unwrap()))
}

fn icon(id: &str) -> String {
    format!("<svg class=\"icon\" aria-hidden=\"true\"><use href=\"#i-{id}\"/></svg>")
}

fn plain(c: i64) -> String {
    money(c, true)
}

fn round_label(c: f64) -> String {
    let t = money(c.round() as i64, true);
    t.strip_suffix(".00").map(str::to_string).unwrap_or(t)
}

fn pct(x: f64) -> String {
    format!("{x}%")
}

fn signed(v: i64) -> String {
    format!("{}{}", if v < 0 { "−" } else { "+" }, money(v.abs(), true))
}

fn net_cell(v: i64) -> String {
    format!("<td class=\"num{}\">{}</td>", if v < 0 { " neg" } else { "" }, signed(v))
}

fn table(heads: &[&str], rows: &str, foot: &str, cls: &str) -> String {
    let th: String = heads.iter().enumerate().map(|(i, h)| {
        let num = i > 0 && !h.is_empty() && !["Account", "Payee", "Category"].contains(h);
        format!("<th scope=\"col\"{}>{}</th>", if num { " class=\"num\"" } else { "" },
            if h.is_empty() { "<span class=\"sr\">Chart</span>" } else { h })
    }).collect();
    let foot = if foot.is_empty() { String::new() } else { format!("<tfoot><tr>{foot}</tr></tfoot>") };
    format!("<table class=\"register report {cls}\">\n    <thead><tr>{th}</tr></thead>\n    <tbody>{rows}</tbody>{foot}</table>")
}

fn share(v: i64, total: i64) -> String {
    if total == 0 {
        String::new()
    } else if v > 0 && (v as f64) / (total as f64) < 0.005 {
        "&lt;1%".into()
    } else {
        format!("{}%", ((v as f64 / total as f64) * 100.0).round() as i64)
    }
}

fn bar_cell(v: i64, max: i64) -> String {
    let w = if max > 0 { (v as f64 / max as f64 * 100.0).max(0.5) } else { 0.0 };
    format!("<td class=\"barcell\" aria-hidden=\"true\"><span class=\"hbar\" style=\"width:{}\"></span></td>", pct(w))
}

fn drill_btn(kind: &str, value: &str, label: &str) -> String {
    format!("<button class=\"cellbtn\" data-drill=\"{kind}\" data-value=\"{v}\"{i}>{l}</button>", v = esc(value),
        i = on(&Intent::RepDrill { kind: kind.into(), value: value.into() }), l = esc(label))
}

fn spend_total(ls: &[&Ln]) -> i64 {
    total(ls.iter().map(|l| -l.amt))
}

fn total_foot(total: i64) -> String {
    format!("<td>Total spending</td><td></td><td class=\"num\">{}</td><td class=\"num share\">100%</td>", plain(total))
}

fn category(ls: &[Ln]) -> Body {
    let ls: Vec<&Ln> = ls.iter().filter(|l| !l.income()).collect();
    let total = spend_total(&ls);
    let parents = sum_by(ls.iter().copied(), |l| parent_of(&l.cat).into());
    let max = parents.first().map_or(0, |x| x.1);
    let rows: String = parents.iter().map(|(p, v)| {
        let kids = sum_by(ls.iter().copied().filter(|l| parent_of(&l.cat) == p && l.cat != *p), |l| l.cat.clone());
        format!("<tr class=\"parent\"><td class=\"clip\">{}</td>{}<td class=\"num\">{}</td><td class=\"num share\">{}</td></tr>",
            drill_btn("parent", p, p), bar_cell(*v, max), plain(*v), share(*v, total))
            + &kids.iter().map(|(c, kv)| format!("<tr class=\"child\"><td class=\"clip\">{}</td><td></td><td class=\"num\">{}</td><td></td></tr>",
                drill_btn("cat", c, c[p.len() + 1..].trim()), plain(*kv))).collect::<String>()
    }).collect();
    Body { head: format!("<b class=\"num\">${}</b><span>Total spending</span>", plain(total)),
        html: table(&["Category", "", "Amount", "Share"], &rows, &total_foot(total), "rep-cat") }
}

fn payee(ls: &[Ln]) -> Body {
    let ls: Vec<&Ln> = ls.iter().filter(|l| !l.income()).collect();
    let total = spend_total(&ls);
    let payees = sum_by(ls.iter().copied(), |l| l.t.payee.clone());
    let max = payees.first().map_or(0, |x| x.1);
    let rows: String = payees.iter().map(|(p, v)| format!(
        "<tr><td class=\"clip\">{}</td>{}<td class=\"num\">{}</td><td class=\"num share\">{}</td></tr>",
        drill_btn("payee", p, p), bar_cell(*v, max), plain(*v), share(*v, total))).collect();
    Body { head: format!("<b class=\"num\">${}</b><span>Total spending · {} payees</span>", plain(total), payees.len()),
        html: table(&["Payee", "", "Amount", "Share"], &rows, &total_foot(total), "rep-cat") }
}

fn months_in((from, to): &(String, String)) -> Vec<String> {
    let mut out = vec![];
    let mut m = month_start(from);
    while m <= *to {
        out.push(m.clone());
        m = add_months(&m, 1);
    }
    out
}

fn axis_label(m: &str, year: bool) -> String {
    let (y, mo, _) = ymd(m);
    format!("{}{}", month_name(mo), if year { format!("<small>{y}</small>") } else { String::new() })
}

/// The next round number at or above `v`, for a chart's top line.
fn nice_max(v: f64) -> f64 {
    if v <= 0.0 {
        return 100.0;
    }
    let p = 10f64.powf(v.log10().floor());
    [1.0, 2.0, 2.5, 5.0, 10.0].iter().map(|k| k * p).find(|x| *x >= v).unwrap_or(10.0 * p)
}

fn inc_exp(r: &(String, String), ls: &[Ln]) -> Body {
    let ms = months_in(r);
    let by: Vec<(String, i64, i64)> = ms.iter().map(|m| {
        let these: Vec<&Ln> = ls.iter().filter(|l| l.t.date[..7] == m[..7]).collect();
        (m.clone(), total(these.iter().filter(|l| l.income()).map(|l| l.amt)), total(these.iter().filter(|l| !l.income()).map(|l| -l.amt)))
    }).collect();
    let (inc, out) = (total(by.iter().map(|x| x.1)), total(by.iter().map(|x| x.2)));
    let top = nice_max(by.iter().map(|x| x.1.max(x.2)).max().unwrap_or(0) as f64);
    let years = ms.first().map(|m| &m[..4]) != ms.last().map(|m| &m[..4]);
    let grid: String = [1.0, 0.75, 0.5, 0.25, 0.0].iter().map(|f| format!("<span class=\"gl\" style=\"bottom:{}\"><i>{}</i></span>",
        pct(f * 100.0), round_label(top * f))).collect();
    let cols: String = by.iter().enumerate().map(|(i, (m, a, b))| format!(
        "<div class=\"col\"><span class=\"bar inc\" style=\"height:{}\"></span><span class=\"bar out\" style=\"height:{}\"></span>\n          <span class=\"xl\">{}</span></div>",
        pct(*a as f64 / top * 100.0), pct(*b as f64 / top * 100.0), axis_label(m, years && (&m[5..7] == "01" || i == 0)))).collect();
    let chart = format!("<figure class=\"chart cols\" aria-hidden=\"true\">\n      <div class=\"plot\">{grid}\n        {cols}</div>\n      \
        <figcaption class=\"legend\"><span><i class=\"key inc\"></i>Income</span><span><i class=\"key out\"></i>Spending</span>\n        \
        <span class=\"scale\">Same scale for every month</span></figcaption></figure>");
    let rows: String = by.iter().map(|(m, a, b)| {
        let (y, mo, _) = ymd(m);
        format!("<tr><td>{} {y}</td><td class=\"num\">{}</td><td class=\"num\">{}</td>{}</tr>", month_name(mo), plain(*a), plain(*b), net_cell(total([*a, -*b])))
    }).collect();
    let net = total([inc, -out]);
    Body {
        head: format!("<b class=\"num{}\">{}${}</b><span>Income {} · spending {}</span>", if net < 0 { " neg" } else { "" },
            if net < 0 { "−" } else { "+" }, money(net.abs(), true), plain(inc), plain(out)),
        html: chart + &table(&["Month", "Income", "Spending", "Difference"], &rows,
            &format!("<td>Total</td><td class=\"num\">{}</td><td class=\"num\">{}</td>{}", plain(inc), plain(out), net_cell(net)), "rep-months"),
    }
}

fn worth(s: &Session, r: &(String, String)) -> Body {
    let t = s.today.as_str();
    let accts = accounts(s);
    let at = |a: &Account, d: &str| total(std::iter::once(a.opening).chain(a.txns.iter().filter(|x| x.date.as_str() <= d).map(|x| x.amt)));
    struct Pt { m: String, d: String, own: i64, owe: i64, net: i64 }
    let pts: Vec<Pt> = months_in(r).into_iter().map(|m| {
        let e = month_end(&m);
        let d = if e.as_str() < t { e } else { t.to_string() };
        let (mut own, mut owe) = (0, 0);
        for a in &accts {
            let v = at(a, &d);
            if v >= 0 { own = total([own, v]) } else { owe = total([owe, -v]) }
        }
        Pt { m, d, own, owe, net: total([own, -owe]) }
    }).collect();
    let lo = pts.iter().map(|p| p.net).min().unwrap_or(0) as f64;
    let hi = pts.iter().map(|p| p.net).max().unwrap_or(0) as f64;
    let step = nice_max((hi - lo).max(hi.abs() * 0.02).max(10000.0) / 4.0);
    let y0 = (lo / step).floor() * step - if hi - lo < step { 2.0 * step } else { 0.0 };
    let y1 = (y0 + step * 4.0).max((hi / step).ceil() * step);
    let yp = |v: f64| 100.0 - (v - y0) / (y1 - y0) * 100.0;
    let n = pts.len();
    let xp = |i: usize| if n == 1 { 50.0 } else { i as f64 / (n - 1) as f64 * 100.0 };
    let mut ticks = vec![];
    let mut v = y0;
    while v <= y1 + 1.0 {
        ticks.push(v);
        v += step;
    }
    let years = pts.first().map(|p| &p.m[..4]) != pts.last().map(|p| &p.m[..4]);
    let grid: String = ticks.iter().map(|v| format!("<span class=\"gl\" style=\"bottom:{}\"><i>{}</i></span>", pct(100.0 - yp(*v)), round_label(*v))).collect();
    let line: Vec<String> = pts.iter().enumerate().map(|(i, p)| format!("{},{}", xp(i), yp(p.net as f64))).collect();
    let dots: String = pts.iter().enumerate().map(|(i, p)| format!("<span class=\"dot\" style=\"left:{};top:{}\"></span>", pct(xp(i)), pct(yp(p.net as f64)))).collect();
    let xls: String = pts.iter().enumerate().map(|(i, p)| format!("<span style=\"left:{}\">{}</span>", pct(xp(i)),
        axis_label(&p.m, years && (&p.m[5..7] == "01" || i == 0)))).collect();
    let chart = format!("<figure class=\"chart line\" aria-hidden=\"true\"><div class=\"plot\">\n      {grid}\n      \
        <svg viewBox=\"0 0 100 100\" preserveAspectRatio=\"none\"><polyline points=\"{}\"/></svg>\n      {dots}\n      <div class=\"xls\">{xls}</div>\n    \
        </div><figcaption class=\"legend\">{}</figcaption></figure>",
        line.join(" "), if y0 > 0.0 { format!("<span class=\"scale\">Axis starts at {}, not zero, so changes are visible</span>", round_label(y0)) } else { String::new() });
    let rows: String = pts.iter().enumerate().map(|(i, p)| format!(
        "<tr><td>{}</td>\n    <td class=\"num\">{}</td><td class=\"num\">{}</td><td class=\"num strong\">{}</td>\n    <td class=\"num\">{}</td></tr>",
        if p.d == t { format!("Today ({})", day_name(&p.d, t)) } else { day_name(&p.d, t) }, plain(p.own), plain(p.owe), plain(p.net),
        if i > 0 { signed(p.net - pts[i - 1].net) } else { String::new() })).collect();
    let (first, last) = (pts.first().unwrap(), pts.last().unwrap());
    let change = last.net - first.net;
    let words = if n < 2 || s.book.accounts.is_empty() {
        "Net worth".to_string()
    } else if change == 0 {
        format!("No change since {}", day_name(&first.d, t))
    } else {
        format!("{} {} since {}", if change < 0 { "Down" } else { "Up" }, money(change.abs(), true), day_name(&first.d, t))
    };
    Body { head: format!("<b class=\"num\">${}</b><span>{words}</span>", plain(last.net)),
        html: chart + &table(&["Month end", "You own", "You owe", "Net worth", "Change"], &rows, "", "rep-months") }
}

fn txns(s: &Session, ls: Vec<Ln>) -> Body {
    let t = s.today.as_str();
    let drill = s.ui.rep.drill.as_ref();
    let mut ls: Vec<Ln> = match drill {
        Some((kind, value)) => ls.into_iter().filter(|l| !l.income() && match kind.as_str() {
            "payee" => l.t.payee == *value,
            "parent" => parent_of(&l.cat) == value,
            _ => l.cat == *value,
        }).collect(),
        None => ls,
    };
    ls.sort_by(|a, b| a.t.date.cmp(&b.t.date));
    let sum = total(ls.iter().map(|l| l.amt));
    let minus = |v: i64| format!("{}{}", if v < 0 { "−" } else { "" }, money(v.abs(), true));
    let rows: String = ls.iter().map(|l| format!(
        "<tr><td>{}</td><td class=\"clip\">{}</td><td class=\"clip\">{}</td>\n    <td class=\"clip\">{}{}</td><td class=\"num\">{}</td></tr>",
        fmt_date(&l.t.date, t), esc(&l.a.name), esc(&l.t.payee), esc(&l.cat),
        if l.t.split.is_some() { " <span class=\"from-split\">(part of a split)</span>" } else { "" }, minus(l.amt))).collect();
    let n = ls.len();
    let head = if drill.is_some() {
        format!("<b class=\"num\">${}</b><span>{n} transaction{} · total spent</span>", money(-sum, true), if n == 1 { "" } else { "s" })
    } else {
        format!("<b class=\"num\">{}${}</b><span>{n} transaction{} · total, money in minus money out</span>",
            if sum < 0 { "−" } else { "" }, money(sum.abs(), true), if n == 1 { "" } else { "s" })
    };
    Body { head, html: table(&["Date", "Account", "Payee", "Category", "Amount"], &rows,
        &format!("<td colspan=\"4\">Total</td><td class=\"num\">{}</td>", minus(sum)), "rep-txns") }
}

fn list(s: &Session) -> String {
    let t = s.today.as_str();
    let all: Vec<&Account> = s.book.accounts.iter().collect();
    let ls = lines(&(format!("{}-01-01", &t[..4]), t.into()), &all, &s.book.income);
    let spent = total(ls.iter().filter(|l| !l.income()).map(|l| -l.amt));
    let got = total(ls.iter().filter(|l| l.income()).map(|l| l.amt));
    let items: String = REPORTS.iter().map(|(id, name, desc)| {
        let peek = match *id {
            "cat" | "payee" => format!("Spent this year: {}", plain(spent)),
            "incexp" => format!("This year: in {}, out {}", plain(got), plain(spent)),
            "worth" => format!("Today: ${}", plain(s.book.net_worth())),
            _ => format!("{} lines this year", ls.len()),
        };
        format!("<li><button class=\"rep-pick\" data-rep-open=\"{id}\"{}><b>{name}</b><span>{desc}</span>\n        <span class=\"peek num\">{peek}</span></button></li>",
            on(&Intent::RepOpen { id: id.to_string() }))
    }).collect();
    format!("<header class=\"sheet-head\"><div><h1>Reports</h1><div class=\"sub\">Choose a report. You can change its dates and accounts, then print it.</div></div></header>\n    \
        <div class=\"table-wrap\"><ul class=\"rep-list\" role=\"list\">\n      {items}\n    </ul></div>")
}

pub fn sheet(s: &Session, msg: &str) -> String {
    let r = &s.ui.rep;
    let Some(id) = r.id.as_deref() else { return list(s) };
    let (_, name, _) = REPORTS.iter().find(|x| x.0 == id).unwrap();
    let t = s.today.as_str();
    let rg = range(r, t);
    let accts = accounts(s);
    let ls = lines(&rg, &accts, &s.book.income);
    let start = accts.iter().flat_map(|a| a.txns.iter().map(|x| x.date.as_str())).min();
    let none = if id == "worth" && r.drill.is_none() {
        start.is_none_or(|st| rg.1.as_str() < st)
    } else {
        !ls.iter().any(|l| matches!(id, "incexp" | "txns") || !l.income())
    };
    let body = match (id, &r.drill) {
        (_, Some(_)) | ("txns", _) => txns(s, ls),
        ("cat", _) => category(&ls),
        ("payee", _) => payee(&ls),
        ("incexp", _) => inc_exp(&rg, &ls),
        _ => worth(s, &rg),
    };
    let opt = |v: &str, label: &str, cur: &str| format!("<option value=\"{}\"{}>{}</option>", esc(v), if v == cur { " selected" } else { "" }, esc(label));
    let acct_opts = opt("all", "All accounts", &r.accts)
        + &s.book.groups.iter().map(|g| opt(&format!("g:{}", g.id), &format!("{} accounts", g.name), &r.accts)).collect::<String>()
        + &s.book.accounts.iter().map(|a| opt(&a.id, &format!("{}{}", a.name, if a.closed { " (closed)" } else { "" }), &r.accts)).collect::<String>();
    let range_opts: String = RANGES.iter().map(|(v, l)| opt(v, l, &r.range)).collect();
    let (back, title) = match &r.drill {
        Some((_, v)) => (format!("<button class=\"linkbtn back\" data-rep-back{}>← {}</button>", on(&Intent::RepBack), esc(name)), format!("{v}: transactions")),
        None => (format!("<button class=\"linkbtn back\" data-rep-list{}>← All reports</button>", on(&Intent::RepList)), name.to_string()),
    };
    let date_input = |k: &str, label: &str, v: &str| format!(
        "<label class=\"rep-date\">{label} <input class=\"field\" name=\"rep.{k}\" data-rep=\"{k}\" data-datekeys=\"{}\"{} value=\"{}\" autocomplete=\"off\"></label>",
        crate::views::DATE_KEYS, change(k), mdy(v));
    let custom = if r.range == "custom" { date_input("from", "From", &rg.0) + "\n        " + &date_input("to", "To", &rg.1) } else { String::new() };
    let content = if none {
        let first = start.filter(|st| rg.1.as_str() < *st).map(|st| {
            let (y, m, d) = ymd(st);
            format!("Your records start on {} {d}, {y}. ", month_name(m))
        }).unwrap_or_default();
        format!("<div class=\"rep-empty\"><p><b>Nothing to show for {}{}.</b></p>\n        <p>{first}Choose other dates or accounts above.</p></div>",
            range_text(&rg), if r.accts == "all" { String::new() } else { format!(" in {}", esc(&accts_text(s))) })
    } else {
        body.html
    };
    format!(r#"<header class="sheet-head rep-head">
      <div>{back}
        <h1>{title}</h1><div class="sub">{rt} · {at}</div></div>
      <div class="headbal">{head}</div>
    </header>
    <div class="filters rep-controls" role="group" aria-label="Report settings">
      <label class="control select"><span class="sr">Dates</span><select name="rep.range" data-rep="range"{rc}>
        {range_opts}</select>{down}</label>
      {custom}
      <label class="control select"><span class="sr">Accounts</span><select name="rep.accts" data-rep="accts"{ac}>{acct_opts}</select>{down}</label>
      <span class="rep-err" role="alert">{err}</span>
    </div>
    <div class="table-wrap rep-body">
      <p class="print-only print-head">OpenQuickLedger · printed {printed}</p>
      {content}
    </div>
    <footer class="toolbar" aria-label="Report actions">
      <button class="btn primary" data-rep-print{print}>Print or Save as PDF…</button>
      <span class="msg" id="msg" role="status" aria-live="polite">{msg}</span>
    </footer>"#,
        title = esc(&title), rt = range_text(&rg), at = esc(&accts_text(s)), head = body.head, rc = change("range"),
        down = icon("down"), ac = change("accts"), err = esc(&r.err),
        printed = { let (y, m, d) = ymd(t); format!("{} {d}, {y}", month_name(m)) }, print = on(&Intent::RepPrint))
}

#[cfg(test)]
mod tests {
    use crate::controller::tests::{go, sample, with};
    use crate::controller::{Intent, View};

    #[test]
    fn spending_leaves_out_transfers_and_income() {
        let mut s = sample();
        go(&mut s, Intent::Menu { id: "rep-cat".into() });
        assert_eq!(s.ui.view, View::Reports);
        let html = super::sheet(&s, "");
        assert!(html.contains("Jan 1 – Dec 10, 2026 · All accounts"));
        assert!(!html.contains("data-value=\"Transfer"));
        assert!(!html.contains("data-value=\"Income"));
    }

    #[test]
    fn income_is_quickens_income_categories_and_money_in_with_no_category() {
        use super::is_income;
        let inc = vec!["Business Income".to_string(), "Personal Income: Paycheck".to_string()];
        assert!(is_income("Business Income", 5000, &inc) && is_income("Personal Income: Paycheck", 5000, &inc));
        assert!(is_income("Income: Pension", 5000, &[]), "the sample book's names");
        assert!(is_income("Uncategorized", 100_000, &inc) && is_income("No category", 1, &inc));
        assert!(!is_income("Uncategorized", -100, &inc) && !is_income("Incomes", 5000, &inc) && !is_income("Groceries", 5000, &inc));
    }

    #[test]
    fn a_from_date_after_the_to_date_is_refused() {
        let mut s = sample();
        go(&mut s, Intent::RepOpen { id: "cat".into() });
        go(&mut s, Intent::RepSet { key: "range".into() });
        s.ui.rep.range = "custom".into();
        s.ui.rep.from = "2026-01-01".into();
        s.ui.rep.to = "2026-06-30".into();
        super::set(&mut s, "from", "7/1/2026");
        assert!(s.ui.rep.err.starts_with("The From date is after"));
        assert_eq!(s.ui.rep.from, "2026-01-01");
    }

    #[test]
    fn print_asks_for_a_report_first_and_an_unknown_report_opens_nothing() {
        let mut s = sample();
        let r = go(&mut s, Intent::Menu { id: "print".into() });
        assert!(!r.print);
        assert_eq!(s.ui.msg.as_ref().unwrap().text, "Open a report first, then print it.");
        go(&mut s, Intent::Menu { id: "rep-horoscope".into() });
        assert_ne!(s.ui.view, View::Reports);
        go(&mut s, Intent::Menu { id: "rep-cat".into() });
        assert!(go(&mut s, Intent::Menu { id: "print".into() }).print);
    }

    #[test]
    fn a_setting_the_report_doesnt_have_changes_nothing() {
        let mut s = sample();
        go(&mut s, Intent::Menu { id: "rep-cat".into() });
        let html = super::sheet(&s, "");
        with(&mut s, Intent::RepSet { key: "colour".into() }, &[("rep.colour", "blue")]);
        assert_eq!(super::sheet(&s, ""), html);
    }

    #[test]
    fn shares_round_and_a_sliver_shows_as_under_one_percent() {
        assert_eq!(super::share(250, 1000), "25%");
        assert_eq!(super::share(1, 1000), "&lt;1%");
        assert_eq!(super::share(5, 0), "");
    }

    #[test]
    fn net_worth_with_no_accounts_just_says_net_worth() {
        let mut s = sample();
        s.book.accounts.clear();
        go(&mut s, Intent::Menu { id: "rep-worth".into() });
        assert!(super::sheet(&s, "").contains("<span>Net worth</span>"));
    }

    #[test]
    fn drilling_into_a_category_lists_only_its_spending() {
        let mut s = sample();
        go(&mut s, Intent::Menu { id: "rep-cat".into() });
        go(&mut s, Intent::RepDrill { kind: "cat".into(), value: "Groceries".into() });
        let html = super::sheet(&s, "");
        assert!(html.contains("Groceries: transactions"), "{html}");
        let rows = html.matches("<tr").count();
        let groceries = html.matches(">Groceries<").count();
        assert!(groceries > 0 && rows > groceries, "{html}");
        assert!(!html.contains(">Dining<") && !html.contains(">Utilities: Water<"));
    }
}
