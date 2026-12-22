//! The views: each region of the page as HTML, made from the session. ui/driver.js wires the data-intent,
//! data-keys and other data- attributes to the controller; docs/adr/0002-mvc-in-rust.md lists them.

use serde_json::Value;

use crate::controller::{Col, ContextTarget, Intent, Session, Sort, View};
use crate::format::{day_name, esc, fmt_date, money, signed_money};
use crate::menu::MenuId;
use crate::model::{Account, Clr, Txn};
use crate::register::{is_transfer_row, split_sum};

/// The keys a date field answers to (format::date_key).
pub const DATE_KEYS: &str = "tT+=-−.>,<wWkKmMhHyYrR";

/// (region, HTML). A region named "parent/child" is an element inside the parent's HTML, filled in after it.
pub fn render(s: &Session) -> Vec<(String, String)> {
    let mut r = vec![
        ("nav".into(), nav(s)),
        ("accounts".into(), accounts(s)),
        ("networth".into(), money(s.book.net_worth(), true)),
        ("band-note".into(), band_note(s)),
        (
            "band-prefs".into(),
            format!(
                "<button class=\"band-btn\"{} aria-current=\"{}\">Preferences</button>",
                menu(MenuId::Settings),
                s.ui.view == View::Settings
            ),
        ),
    ];
    match (s.ui.view, s.cur()) {
        (View::Account, Some(a)) => {
            r.push(("sheet".into(), register(s, a)));
            r.push(("sheet/rows".into(), rows(s, a)));
            r.push(("sheet/msg".into(), msg(s)));
            if s.ui.details {
                r.push(("sheet/details".into(), details(s, a)));
            }
        }
        (View::Bills, _) => r.push(("sheet".into(), crate::bills::sheet(s, &msg(s)))),
        (View::All, _) => {
            r.extend(crate::all::regions(s));
            r.push(("sheet/msg".into(), msg(s)));
        }
        (View::Reports, _) => r.push(("sheet".into(), crate::reports::sheet(s, &msg(s)))),
        (View::Reconcile, Some(a)) => r.push(("sheet".into(), crate::reconcile::sheet(s, a, &msg(s)))),
        (View::Empty, _) => r.push(("sheet".into(), no_accounts())),
        (View::Settings, _) => {
            r.push(("sheet".into(), crate::gate::settings(s)));
            r.push(("sheet/msg".into(), msg(s)));
        }
        (View::Account | View::Reconcile, None) => r.push(("sheet".into(), no_account_open())),
    }
    r.push(("live".into(), crate::reconcile::live(s)));
    r.push(("split-dlg".into(), split(s)));
    r.push(("form-dlg".into(), crate::forms::render(s)));
    r.push(("gate".into(), crate::gate::render(s)));
    r.push(("payee-list".into(), options(s.book.payees())));
    let own = crate::register::edit_account(s).or_else(|| crate::list::picked(s).map(|(ai, _)| ai));
    let own = own.map(|ai| &s.book.accounts[ai].id).or(s.ui.id.as_ref());
    let xfers =
        s.book.accounts.iter().filter(|a| Some(&a.id) != own && !a.closed).map(|a| format!("Transfer: {}", a.name));
    r.push(("cat-list".into(), options(s.book.categories.iter().cloned().chain(xfers).collect())));
    r
}

/// ` data-intent="…"`: what a click sends.
pub(crate) fn on(i: &Intent) -> String {
    format!(" data-intent=\"{}\"", esc(&serde_json::to_string(i).unwrap()))
}

pub(crate) fn attr(name: &str, json: &impl serde::Serialize) -> String {
    format!(" {name}=\"{}\"", esc(&serde_json::to_string(json).unwrap()))
}

fn menu(id: MenuId) -> String {
    on(&Intent::Menu { id: id.id() })
}

pub(crate) fn icon(id: &str) -> String {
    format!("<svg class=\"icon\" aria-hidden=\"true\"><use href=\"#i-{id}\"/></svg>")
}

fn neg(c: i64) -> &'static str {
    if c < 0 {
        " neg"
    } else {
        ""
    }
}

fn disabled(off: bool) -> &'static str {
    if off {
        " disabled"
    } else {
        ""
    }
}

fn options(xs: Vec<String>) -> String {
    xs.iter().map(|x| format!("<option value=\"{}\">", esc(x))).collect()
}

/* ---------- sidebar and band ---------- */

fn days_from(date: &str, today: &str) -> i64 {
    crate::format::day_number(date) - crate::format::day_number(today)
}

fn nav(s: &Session) -> String {
    let due = s.book.reminders.iter().filter(|r| r.amt < 0 && days_from(&r.next, &s.today) <= 7).count();
    let item = |v: View, label: &str, extra: String| {
        format!(
            "<button class=\"side-item\" data-view=\"{}\"{} aria-current=\"{}\">{label}{extra}</button>",
            serde_json::to_value(v).unwrap().as_str().unwrap(),
            on(&Intent::Open { view: v }),
            s.ui.view == v
        )
    };
    item(View::All, "All Transactions", String::new())
        + &item(
            View::Bills,
            "Bills",
            format!(
                " <span class=\"due\" id=\"due-count\">{}</span>",
                if due > 0 { format!("{due} due") } else { String::new() }
            ),
        )
        + &item(View::Reports, "Reports", String::new())
}

fn accounts(s: &Session) -> String {
    let mut h = String::new();
    for g in &s.book.groups {
        let all: Vec<&Account> = s.book.accounts.iter().filter(|a| a.group == g.id).collect();
        if all.is_empty() {
            continue;
        }
        let mut shown: Vec<&Account> = all.iter().copied().filter(|a| !a.hidden || s.ui.show_hidden).collect();
        shown.sort_by_key(|a| a.closed);
        let total = crate::format::total(all.iter().map(|a| a.balance()));
        h += &format!("<div class=\"group\" role=\"group\" aria-labelledby=\"g-{id}\">\
            <div class=\"group-head label\" id=\"g-{id}\"><span><span class=\"chip\" style=\"background:{chip}\"></span>{name}</span>\
            <span class=\"num{n}\">{t}</span></div>", id = esc(&g.id), chip = esc(&g.chip), name = esc(&g.name),
            n = neg(total), t = money(total, true));
        for a in shown {
            let b = a.balance();
            let cur = matches!(s.ui.view, View::Account | View::Reconcile) && s.ui.id.as_ref() == Some(&a.id);
            let un = a.txns.iter().filter(|t| t.unrev.is_some()).count();
            let dot = if un > 0 {
                format!("<span class=\"dl-dot\" title=\"{un} from the bank not reviewed\"><span class=\"sr\">, {un} not reviewed</span></span>")
            } else {
                String::new()
            };
            let tag = if a.closed {
                "<span class=\"tag\">Closed</span>"
            } else if a.hidden {
                "<span class=\"tag\">Hidden</span>"
            } else {
                ""
            };
            h += &format!(
                "<button class=\"side-item acct{closed}\" data-acct=\"{id}\"{intent}{ctx} aria-current=\"{cur}\">\
                <span title=\"{name}\">{name}</span>{dot}{tag}<span class=\"num{n}\">{b}</span></button>",
                closed = if a.closed { " closed" } else { "" },
                id = esc(&a.id),
                intent = on(&Intent::OpenAccount { id: a.id.clone() }),
                ctx = attr("data-context", &ContextTarget::Account(a.id.clone())),
                name = esc(&a.name),
                n = neg(b),
                b = money(b, true)
            );
        }
        h += "</div>";
    }
    let hidden = s.book.accounts.iter().filter(|a| a.hidden).count();
    if hidden > 0 {
        h += &format!(
            "<button class=\"show-hidden\" data-toggle-hidden{} aria-pressed=\"{}\">{}</button>",
            on(&Intent::ToggleHidden),
            s.ui.show_hidden,
            if s.ui.show_hidden { "Hide hidden accounts".into() } else { format!("Show hidden accounts ({hidden})") }
        );
    }
    h + &format!(
        "<button class=\"show-hidden add-acct\" data-new-acct{}>{} Add account</button>",
        menu(MenuId::NewAccount),
        icon("plus")
    )
}

fn band_note(s: &Session) -> String {
    match (&s.save_blocked, s.sample) {
        (Some(why), _) => format!("<span class=\"sample blocked\" role=\"alert\">{}</span>", esc(why)),
        (None, true) => "<span class=\"sample\">Sample data</span>".into(),
        _ => String::new(),
    }
}

/* ---------- register ---------- */

fn extra_date<'a>(a: &'a Account, key: &str) -> Option<&'a str> {
    match a.extra.get(key)? {
        Value::String(d) => Some(d),
        Value::Object(o) => o.get("date")?.as_str(),
        _ => None,
    }
}

fn register(s: &Session, a: &Account) -> String {
    let (out_l, in_l) = a.labels();
    let b = a.balance();
    let group = s.book.groups.iter().find(|g| g.id == a.group).map(|g| g.name.as_str()).unwrap_or("");
    let sel = crate::list::picked_shown(s).is_some();
    let mut sub_text =
        [group, a.note.as_str()].iter().filter(|x| !x.is_empty()).map(|x| esc(x)).collect::<Vec<_>>().join(" · ");
    if let Some(d) = extra_date(a, "recon") {
        sub_text += &format!(" · reconcile in progress ({} statement)", day_name(d, &s.today));
    } else if let Some(d) = extra_date(a, "lastRec") {
        sub_text += &format!(" · last reconciled to the {} statement", day_name(d, &s.today));
    }
    if let Some(d) = extra_date(a, "lastImport") {
        sub_text += &format!(" · last import {}", day_name(d, &s.today));
    }
    let closed = if a.closed {
        format!("<div class=\"notice\">{}<span>This account is closed. Its history is kept, but it takes no new transactions.</span>\
            <button class=\"linkbtn\"{}>Reopen account</button></div>", icon("lock"), on(&Intent::Reopen))
    } else {
        String::new()
    };
    let off = !sel || a.closed;
    format!(
        r#"<header class="sheet-head">
      <div><h1>{name}{stamp}</h1><div class="sub">{sub_text}</div></div>
      <div class="headbal"><b class="num{bn}">{bal}</b>
        <span>Balance today · cleared {clr}</span></div>
    </header>
    {closed}{notice}
    {filters}
    <div class="reg-body">
    <div class="table-wrap">
      <table class="register" aria-label="{name} register">
        <colgroup><col class="w-clr"><col class="w-date"><col class="w-chk"><col><col class="w-cat"><col class="w-amt"><col class="w-amt"><col class="w-bal"></colgroup>
        <thead><tr>{h_clr}{h_date}
          {h_num}{h_payee}{h_cat}
          {h_out}{h_in}
          <th scope="col" class="num bal"{bal_t}>Balance</th></tr></thead>
        <tbody id="rows"{idle}></tbody>
      </table>
    </div>{aside}
    </div>
    <footer class="toolbar" aria-label="Register actions">
      <button class="btn primary" data-new{new}{new_off}>{plus} New</button>
      <button class="btn" data-act="edit"{edit}{o}>Edit</button>
      <button class="btn" data-act="split"{split}{o}>Split…</button>
      <button class="btn" data-act="delete"{del}{o}>Delete</button>
      <button class="btn" data-act="schedule"{sched}>Schedule…</button>
      <button class="btn" data-act="details"{det} aria-pressed="{det_on}">Details</button>
      <span class="msg" id="msg" role="status" aria-live="polite"></span>
      <button class="btn" data-act="reconcile"{rec}{new_off}>Reconcile…</button><button class="btn" data-act="import"{imp}>Import file…</button>
    </footer>"#,
        aside = if s.ui.details {
            "\n    <aside class=\"details\" id=\"details\" aria-label=\"Transaction details\"></aside>"
        } else {
            ""
        },
        det = on(&Intent::ToggleDetails),
        det_on = s.ui.details,
        h_clr = sort_th(s.ui.reg.sort, Col::Clr, "col-clr", "<abbr title=\"Cleared\">Clr</abbr>", "Cleared"),
        h_date = sort_th(s.ui.reg.sort, Col::Date, "", "Date", "Date"),
        h_num = sort_th(s.ui.reg.sort, Col::Num, "col-num", "Check #", "Check number"),
        h_payee = sort_th(s.ui.reg.sort, Col::Payee, "", "Payee", "Payee"),
        h_cat = sort_th(s.ui.reg.sort, Col::Cat, "", "Category", "Category"),
        h_out = sort_th(s.ui.reg.sort, Col::Out, "num", out_l, out_l),
        h_in = sort_th(s.ui.reg.sort, Col::In, "num", in_l, in_l),
        bal_t = if crate::register::by_date(s) { "" } else { " title=\"Sort by Date to see the running balance.\"" },
        name = esc(&a.name),
        stamp = crate::reconcile::stamp(s, a),
        bn = neg(b),
        bal = signed_money(b),
        clr = money(a.cleared(), true),
        notice = import_notice(s, a),
        plus = icon("plus"),
        filters = filter_bar(s, Some(a)),
        idle = attr(
            "data-idle-keys",
            &serde_json::json!({ "ArrowDown": Intent::Move { step: 1 }, "ArrowUp": Intent::Move { step: -1 } })
        ),
        new = on(&Intent::Edit { id: None }),
        new_off = disabled(a.closed),
        edit = on(&Intent::Edit { id: s.list().sel }),
        split = on(&Intent::OpenSplit { id: s.list().sel }),
        del = on(&Intent::Delete),
        o = disabled(off),
        sched = menu(MenuId::TxnSchedule),
        rec = menu(MenuId::Reconcile),
        imp = menu(MenuId::Import)
    )
}

/// The search and filter row over the list. The register (`a`) words its type options by the account and has the
/// bank-download statuses; All Transactions has no single account.
pub(crate) fn filter_bar(s: &Session, a: Option<&Account>) -> String {
    let f = &s.list().filters;
    let opt = |cur: &str, value: &str, text: &str| {
        format!("<option value=\"{value}\"{}>{text}</option>", if cur == value { " selected" } else { "" })
    };
    let filter = |key: &str| {
        format!(" name=\"filter.{key}\"{}", attr("data-change-intent", &Intent::Filter { key: key.into() }))
    };
    let (what, out, inn, downloads) = match a {
        Some(a) => {
            let (out_l, in_l) = a.labels();
            ("this register", format!("{out_l}s"), format!("{in_l}s"), true)
        }
        None => ("all transactions", "Money out".to_string(), "Money in".to_string(), false),
    };
    format!(
        r#"<div class="filters" role="search" aria-label="Filter {what}">
      <label class="control select"><span class="sr">Dates</span><select{fdate}>
        {d1}{d2}{d3}{d4}{d5}</select>{down}</label>
      <label class="control select"><span class="sr">Transaction type</span><select{ftype}>
        {t1}{t2}{t3}</select>{down}</label>
      <label class="control select"><span class="sr">Status</span><select{fstatus}>
        {s1}{s2}{s3}{s4}{s5}<optgroup label="Downloads">{s6}{s7}</optgroup></select>{down}</label>
      <button class="linkbtn" data-reset{reset}{reset_hidden}>Reset Filters</button>
      <label class="control search">{search}<input type="search" name="filter.q" value="{q}"{qin}{qkeys}
        placeholder="Search payee, category, amount" aria-label="Search {what}"></label>
    </div>"#,
        down = icon("down"),
        search = icon("search"),
        fdate = filter("date"),
        ftype = filter("type"),
        fstatus = filter("status"),
        d1 = opt(&f.date, "all", "All Dates"),
        d2 = opt(&f.date, "month", "This Month"),
        d3 = opt(&f.date, "lastmonth", "Last Month"),
        d4 = opt(&f.date, "last30", "Last 30 Days"),
        d5 = opt(&f.date, "year", "This Year"),
        t1 = opt(&f.kind, "all", "Any Type"),
        t2 = opt(&f.kind, "out", &out),
        t3 = opt(&f.kind, "in", &inn),
        s1 = opt(&f.status, "any", "Any Status"),
        s2 = opt(&f.status, "unc", "Uncleared"),
        s3 = opt(&f.status, "clr", "Cleared"),
        s4 = opt(&f.status, "rec", "Reconciled"),
        s5 = opt(&f.status, "uncat", "Uncategorized"),
        s6 = opt(&f.status, "unrev", "Not Reviewed"),
        s7 = if downloads { opt(&f.status, "lastdl", "Last Downloaded") } else { String::new() },
        reset = on(&Intent::ResetFilters),
        reset_hidden = if f.active() { "" } else { " hidden" },
        q = esc(&f.q),
        qin = attr("data-input-intent", &Intent::Filter { key: "q".into() }),
        qkeys = attr("data-keys", &serde_json::json!({ "Escape": Intent::ClearSearch })),
    )
}

/// A register column header that sorts by its column when clicked.
pub(crate) fn sort_th(sort: Sort, col: Col, class: &str, label: &str, name: &str) -> String {
    let (cur, back) = (sort.col == col, sort.back);
    let aria = if !cur {
        String::new()
    } else if back {
        " aria-sort=\"descending\"".into()
    } else {
        " aria-sort=\"ascending\"".into()
    };
    let arrow = if cur { icon(if back { "down" } else { "up" }) } else { String::new() };
    let then = if cur && !back { "the other way" } else { name };
    format!(
        "<th scope=\"col\" class=\"{class}\"{aria}><button type=\"button\" class=\"sorter\" data-sort=\"{}\"{} \
        title=\"Sort by {then}\">{label}{arrow}</button></th>",
        col.name(),
        on(&Intent::Sort { col })
    )
}

fn import_notice(s: &Session, a: &Account) -> String {
    let un = a.txns.iter().filter(|t| t.unrev.is_some()).count();
    if un == 0 {
        return String::new();
    }
    let nw = a.txns.iter().filter(|t| t.unrev.as_deref() == Some("new")).count();
    let parts: Vec<String> =
        [(nw, "new"), (un - nw, "matched")].iter().filter(|(n, _)| *n > 0).map(|(n, w)| format!("{n} {w}")).collect();
    let show = if s.ui.reg.filters.status == "unrev" {
        String::new()
    } else {
        format!("<button class=\"linkbtn\" data-imp-show{}>Show them</button>", on(&Intent::ShowUnreviewed))
    };
    format!(
        "<div class=\"notice dl-notice\"><span class=\"dl-dot\" aria-hidden=\"true\"></span>\
        <span>{} from the bank {} not reviewed yet.</span>{show}\
        <button class=\"linkbtn\" data-imp-reviewed{}>Mark all reviewed</button></div>",
        parts.join(" and "),
        if un == 1 { "is" } else { "are" },
        on(&Intent::Review { id: None })
    )
}

fn rows(s: &Session, a: &Account) -> String {
    let card = a.kind == "card";
    let mut run = a.opening;
    let runs: std::collections::HashMap<i64, i64> = a
        .txns
        .iter()
        .map(|t| {
            run = crate::format::total([run, t.amt]);
            (t.id, run)
        })
        .collect();
    let vis = crate::list::rows(s);
    let editing = s.ui.edit.as_ref().map(|e| e.id);
    let mut h: String =
        vis.iter()
            .map(|(_, t)| {
                if editing == Some(Some(t.id)) {
                    edit_rows(s, a, false)
                } else {
                    view_row(s, a, t, runs[&t.id], card)
                }
            })
            .collect();
    if vis.is_empty() && !a.txns.is_empty() && s.ui.reg.filters.active() {
        h += &format!(
            "<tr class=\"empty\"><td colspan=\"8\">No transactions match these filters. \
            <button class=\"linkbtn\" data-reset{}>Reset Filters</button></td></tr>",
            on(&Intent::ResetFilters)
        );
    } else if a.txns.is_empty() && s.ui.edit.is_none() {
        h += "<tr class=\"empty\"><td colspan=\"8\">No transactions yet. Click New to type one in, or Import file… to bring them in from the bank.</td></tr>";
    }
    if !a.closed {
        h += &if editing == Some(None) {
            edit_rows(s, a, false)
        } else {
            format!("<tr class=\"newrow\"><td></td><td>{}</td><td></td>\
                <td colspan=\"4\"><button class=\"newbtn\" data-new{}>New transaction…</button></td><td class=\"bal\"></td></tr>",
                fmt_date(&s.today, &s.today), on(&Intent::Edit { id: None }))
        };
    }
    h
}

/// The register's keys, on each row: arrows move, Return edits, Delete deletes.
fn row_keys(id: i64) -> String {
    attr(
        "data-keys",
        &serde_json::json!({
            "ArrowDown": Intent::Move { step: 1 }, "ArrowUp": Intent::Move { step: -1 },
            "Enter": Intent::Edit { id: Some(id) }, "Delete": Intent::Delete, "Backspace": Intent::Delete,
        }),
    )
}

/// The cleared mark, a button that toggles it (or, on a reconciled row, unmarks it after asking).
pub(crate) fn tick(t: &Txn, closed: bool) -> String {
    let off = disabled(closed);
    if t.clr == Clr::Reconciled {
        format!(
            "<button class=\"tick\" data-state=\"R\"{}{off} title=\"Reconciled. Click to unmark it.\" \
            aria-label=\"Reconciled. Click to unmark it.\">R</button>",
            on(&Intent::Unreconcile { id: t.id })
        )
    } else {
        format!(
            "<button class=\"tick\" data-state=\"{}\"{}{off} aria-label=\"{}\">{}</button>",
            t.clr.code(),
            on(&Intent::ToggleCleared { id: t.id }),
            if t.clr == Clr::No { "Not cleared. Click to mark cleared." } else { "Cleared. Click to unmark." },
            if t.clr == Clr::No { String::new() } else { icon("check") }
        )
    }
}

fn view_row(s: &Session, a: &Account, t: &Txn, run: i64, card: bool) -> String {
    let tick = tick(t, a.closed);
    let cat = match &t.split {
        Some(ls) => format!(
            "<button class=\"cellbtn\" data-split-open{} title=\"{}\">{}</button>",
            on(&Intent::OpenSplit { id: Some(t.id) }),
            esc(&ls.iter().map(|l| l.cat.as_str()).collect::<Vec<_>>().join(", ")),
            t.cat_text()
        ),
        None => esc(&t.cat),
    };
    let dl = match t.unrev.as_deref() {
        Some(u) => {
            let what = if u == "new" { "New from the bank" } else { "Matched to one you typed" };
            format!(
                "<button class=\"dl {u}\"{} title=\"{what}. Click to mark as reviewed.\" \
                aria-label=\"{what}, not reviewed. Mark as reviewed.\">{}</button>",
                on(&Intent::Review { id: Some(t.id) }),
                if u == "new" { "New" } else { "" }
            )
        }
        None => String::new(),
    };
    let bank = t.bank.as_ref().map(|b| format!("&#10;Bank’s description: {}", esc(b))).unwrap_or_default();
    let cur = s.list().sel == Some(t.id);
    format!(
        "<tr data-id=\"{id}\" class=\"{hand}\"{sel}{dbl}{keys}{ctx} aria-selected=\"{cur}\" tabindex=\"{tab}\">\
        <td class=\"col-clr\">{tick}</td><td>{date}</td><td>{num}</td>\
        <td class=\"clip\" title=\"{payee}{bank}\">{dl}{payee}{memo}</td>\
        <td class=\"clip{xfer}\" title=\"{cat_t}\">{cat}</td>\
        <td class=\"num\">{out}</td><td class=\"num\">{inn}</td>\
        <td class=\"num bal{rn}\">{run}</td></tr>",
        id = t.id,
        hand = if t.hand { "hand" } else { "" },
        sel = on(&Intent::Select { id: t.id }),
        dbl = attr("data-dblintent", &Intent::Edit { id: Some(t.id) }),
        keys = row_keys(t.id),
        ctx = attr("data-context", &ContextTarget::Txn(t.id)),
        tab = if cur { 0 } else { -1 },
        date = fmt_date(&t.date, &s.today),
        num = esc(&t.num),
        payee = esc(&t.payee),
        memo = if t.memo.is_empty() { String::new() } else { format!("<span class=\"memo\">{}</span>", esc(&t.memo)) },
        xfer = if is_transfer_row(t) { " xfer" } else { "" },
        cat_t = esc(&t.cat_text()),
        out = if t.amt < 0 { money(-t.amt, true) } else { String::new() },
        inn = if t.amt > 0 { money(t.amt, true) } else { String::new() },
        rn = if run < 0 && !card { " neg" } else { "" },
        run = if crate::register::by_date(s) { money(run, true) } else { String::new() }
    )
}

/// The details panel (Quicken's Inspector): everything about the selected transaction, and where its transfer goes.
fn details(s: &Session, a: &Account) -> String {
    let head = format!(
        "<header><h2>Details</h2><button type=\"button\" class=\"iconbtn\" data-details-close{} \
        aria-label=\"Hide details\">{}</button></header>",
        on(&Intent::ToggleDetails),
        icon("x")
    );
    let Some(t) = crate::list::picked_shown(s).and_then(|(_, id)| a.txn(id)) else {
        return head + "<p class=\"none\">Choose a transaction to see its details.</p>";
    };
    let (out_l, in_l) = a.labels();
    let row = |k: &str, v: String| format!("<dt>{k}</dt><dd>{v}</dd>");
    let or_none = |v: &str| if v.is_empty() { "<span class=\"none\">None</span>".to_string() } else { esc(v) };
    let go = |id: i64, text: &str| {
        format!("<button type=\"button\" class=\"linkbtn\" data-go{}>{text}</button>", on(&Intent::GoTo { id }))
    };
    let mut h = format!("{head}<div class=\"d-main\"><h3>{}</h3><dl>", esc(&t.payee));
    h += &row("Date", fmt_date(&t.date, &s.today));
    h += &row(if t.amt < 0 { out_l } else { in_l }, money(t.amt.abs(), true));
    if !t.num.is_empty() {
        h += &row("Check #", esc(&t.num));
    }
    if t.split.is_none() {
        h += &row("Category", or_none(&t.cat));
    }
    h += &row("Memo", or_none(&t.memo));
    h += &row(
        "Status",
        match t.clr {
            Clr::Reconciled => "Reconciled",
            Clr::Cleared => "Cleared",
            Clr::No => "Not cleared",
        }
        .into(),
    );
    h += "</dl></div><div class=\"d-more\">";
    let leg_of = |link: Option<&str>| {
        s.book.find_linked(link, t.id).map(|(oa, ot)| (&s.book.accounts[oa].name, s.book.accounts[oa].txns[ot].id))
    };
    if let Some(ls) = &t.split {
        h += &format!("<h4>Split into {} lines</h4><table class=\"details-split\"><tbody>", ls.len());
        for l in ls {
            let cat = match leg_of(l.link.as_deref()) {
                Some((name, id)) => go(id, &format!("Transfer: {}", esc(name))),
                None => or_none(&l.cat),
            };
            h += &format!(
                "<tr><td>{cat}{}</td><td class=\"num\">{}</td></tr>",
                if l.memo.is_empty() { String::new() } else { format!("<span class=\"memo\">{}</span>", esc(&l.memo)) },
                signed_money(l.amt)
            );
        }
        h += "</tbody></table>";
    } else if let Some((ai, src)) = s.book.split_of(t) {
        h += &format!(
            "<p>One line of a split in {}. {}</p>",
            esc(&s.book.accounts[ai].name),
            go(src.id, &format!("Go to “{}”", esc(&src.payee)))
        );
    } else if let Some((name, id)) = leg_of(t.link.as_deref()) {
        h += &format!(
            "<p>Money moves {} {}. {}</p>",
            if t.amt < 0 { "to" } else { "from" },
            esc(name),
            go(id, &format!("Go to it in {}", esc(name)))
        );
    }
    if t.bank.is_some() || t.dl.is_some() {
        h += "<h4>From the bank</h4><dl>";
        if let Some(b) = &t.bank {
            h += &row("Bank’s description", esc(b));
        }
        h += &row("Reviewed", if t.unrev.is_some() { "Not yet" } else { "Yes" }.into());
        h += "</dl>";
    }
    let edit = if a.closed || s.book.split_of(t).is_some() { " disabled".to_string() } else { String::new() };
    h + &format!("<div class=\"details-acts\"><button type=\"button\" class=\"btn\" data-details-edit{}{edit}>Edit…</button></div></div>",
        on(&Intent::Edit { id: Some(t.id) }))
}

/// The editing row and its bar. In All Transactions (`all`) the row shows the account where the register has
/// Check #, which moves into the bar, and there is no Balance column.
pub(crate) fn edit_rows(s: &Session, a: &Account, all: bool) -> String {
    let e = s.ui.edit.as_ref().unwrap();
    let d = &e.draft;
    let (out_l, in_l) = a.labels();
    let field = |name: &str, value: &str, label: &str, extra: &str| {
        format!("<input class=\"field{}\" name=\"edit.{name}\" value=\"{}\" aria-label=\"{label}\" autocomplete=\"off\" {extra}>",
            if name == "out" || name == "in" { " num" } else { "" }, esc(value))
    };
    let tick = if d.clr == Clr::Reconciled {
        "<span class=\"tick\" data-state=\"R\">R</span>".to_string()
    } else {
        format!(
            "<span class=\"tick\" data-state=\"{}\">{}</span>",
            d.clr.code(),
            if d.clr == Clr::No { String::new() } else { icon("check") }
        )
    };
    let keys = attr("data-keys", &serde_json::json!({ "Enter": Intent::SaveEdit, "Escape": Intent::CancelEdit }));
    let split_edit = on(&Intent::OpenSplit { id: None });
    let cat = match &d.split {
        Some(ls) => format!("<button class=\"cellbtn\"{split_edit}>Split ({}) · edit…</button>", ls.len()),
        None => field("cat", &d.cat, "Category", "list=\"cat-list\""),
    };
    let payee_extra = format!("list=\"payee-list\"{}", attr("data-change-intent", &Intent::PayeeChosen));
    let row_id = e.id.map(|i| i.to_string()).unwrap_or_else(|| "new".into());
    format!(
        r#"<tr class="editing" data-id="{row_id}"{keys}>
    <td class="col-clr">{tick}</td>
    <td>{date}</td>
    <td{third_c}>{third}</td>
    <td>{payee}</td>
    <td>{cat}</td>
    <td>{out}</td>
    <td>{inn}</td>{bal}</tr>
  <tr class="editbar"{keys}><td colspan="7"><div class="editbar-in">{num_bar}
      <label class="memo-field"><span>Memo</span>{memo}</label>
      <span class="err" role="alert">{err}</span>
      <span class="hint" id="edit-hint"{hint_hidden}>{hint}</span>
      <span class="actions"><button class="btn" data-split-edit{split_edit}>Split…</button>
        <button class="btn" data-cancel{cancel}>Cancel</button><button class="btn primary" data-save{save}>Save</button></span>
    </div></td>{bal}</tr>"#,
        third = if all { esc(&a.name) } else { field("num", &d.num, "Check number", "inputmode=\"numeric\"") },
        third_c = if all { " class=\"clip\"" } else { "" },
        num_bar = if all {
            format!(
                "\n      <label class=\"num-field\"><span>Check #</span>{}</label>",
                field("num", &d.num, "Check number", "inputmode=\"numeric\"")
            )
        } else {
            String::new()
        },
        bal = if all { "" } else { "\n    <td class=\"bal\"></td>" },
        date = field(
            "date",
            &d.date,
            "Date",
            &format!("aria-describedby=\"edit-hint\" data-datekeys=\"{}\"", esc(DATE_KEYS))
        ),
        payee = field("payee", &d.payee, "Payee", &payee_extra),
        out = field("out", &d.out, out_l, "inputmode=\"decimal\" data-clears=\"edit.in\""),
        inn = field("in", &d.inn, in_l, "inputmode=\"decimal\" data-clears=\"edit.out\""),
        memo = field("memo", &d.memo, "Memo", ""),
        err = esc(&e.error),
        hint_hidden = if e.error.is_empty() { "" } else { " hidden" },
        hint = e
            .hint
            .as_deref()
            .map(esc)
            .unwrap_or_else(|| "Return saves, Esc cancels. In the date: t is today, + and − move a day.".into()),
        cancel = on(&Intent::CancelEdit),
        save = on(&Intent::SaveEdit)
    )
}

fn msg(s: &Session) -> String {
    let Some(m) = &s.ui.msg else { return String::new() };
    let mut h = esc(&m.text);
    if let (true, Some(label)) = (m.undo, s.undo_label()) {
        h += &format!(
            " <button class=\"linkbtn\" data-undo{} aria-label=\"Undo {}\">Undo</button>",
            on(&Intent::Undo),
            esc(label)
        );
    }
    h
}

/* ---------- split window ---------- */

fn split(s: &Session) -> String {
    let (Some(d), Some(e), Some(ai)) = (&s.ui.split, &s.ui.edit, crate::register::edit_account(s)) else {
        return String::new();
    };
    let a = &s.book.accounts[ai];
    let (out_l, in_l) = a.labels();
    let kind = if d.sign < 0 { out_l } else { in_l }.to_lowercase();
    let n_lines = d.lines.len();
    let lines: String = d.lines.iter().enumerate().map(|(n, l)| {
        let input = |k: &str, v: &str, label: &str, extra: &str| format!(
            "<input class=\"field{}\" name=\"split.{n}.{k}\" value=\"{}\" aria-label=\"Line {} {label}\" autocomplete=\"off\"{}{extra}>",
            if k == "amt" { " num" } else { "" }, esc(v), n + 1, attr("data-input-intent", &Intent::SplitChanged));
        format!("<tr><td>{}</td><td>{}</td><td>{}</td><td><button type=\"button\" class=\"iconbtn\"{} aria-label=\"Remove line {}\"{}>{}</button></td></tr>",
            input("cat", &l.cat, "category", " list=\"cat-list\""), input("memo", &l.memo, "memo", ""),
            input("amt", &l.raw, "amount", " inputmode=\"decimal\""),
            on(&Intent::SplitRemoveLine { n }), n + 1, disabled(n_lines < 2), icon("x"))
    }).collect();
    let (sum, bad) = split_sum(d);
    let left = d.total - sum;
    format!(
        r#"<form{keys}>
    <header><h2 id="split-title">Split “{payee}”</h2>
      <p>Spread this {kind} across several categories. The lines must add up to the amount.</p></header>
    <table class="split-lines"><colgroup><col style="width:42%"><col><col style="width:140px"><col style="width:52px"></colgroup>
      <thead><tr><th scope="col">Category</th><th scope="col">Memo</th><th scope="col" class="num">Amount</th><th scope="col"><span class="sr">Remove</span></th></tr></thead>
      <tbody>{lines}</tbody></table>
    <div class="split-add"><button type="button" class="btn" data-add-line{add}>{plus} Add line</button></div>
    <dl class="split-sum" aria-live="polite"><dt>Amount</dt><dd class="num">{total}</dd>
      <dt>Lines add up to</dt><dd class="num">{sum}</dd>
      <dt>Left to assign</dt><dd class="num{off}">{left}</dd>{bad}</dl>
    <footer><button type="button" class="btn" data-adjust{adjust}{adj_hidden}>Make the amount {abs_sum}</button><span class="end"></span>
      <button type="button" class="btn" data-split-cancel{cancel}>Cancel</button>
      <button type="button" class="btn primary" data-split-done{done}{done_off}>Done</button></footer></form>"#,
        keys = attr("data-keys", &serde_json::json!({ "Enter": Intent::SplitDone })),
        payee = esc(if e.draft.payee.is_empty() { "New transaction" } else { &e.draft.payee }),
        add = on(&Intent::SplitAddLine),
        plus = icon("plus"),
        total = money(d.total.abs(), true),
        sum = money(sum * d.sign, true),
        off = if left != 0 { " off" } else { "" },
        left = money(left * d.sign, true),
        bad = if bad { "<dt class=\"off wide\">One of the amounts is not a number.</dt>" } else { "" },
        adjust = on(&Intent::SplitAdjust),
        adj_hidden = if left == 0 || bad || sum == 0 { " hidden" } else { "" },
        abs_sum = money(sum.abs(), true),
        cancel = on(&Intent::SplitCancel),
        done = on(&Intent::SplitDone),
        done_off = disabled(left != 0 || bad)
    )
}

/* ---------- other sheets ---------- */

fn no_accounts() -> String {
    format!(
        "<div class=\"placeholder\"><h2>No accounts yet</h2>\
        <p>Add an account and type in its balance, or bring one in from a file downloaded from your bank.</p>\
        <div class=\"gate-row center\"><button class=\"btn primary\"{}>{} Add account…</button>\
        <button class=\"btn\"{}>Import Bank File…</button></div></div>",
        menu(MenuId::NewAccount),
        icon("plus"),
        menu(MenuId::Import)
    )
}

fn no_account_open() -> String {
    "<div class=\"placeholder\"><h2>No account open</h2><p>Choose an account in the sidebar.</p></div>".into()
}

#[cfg(test)]
mod tests;
