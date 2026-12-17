//! All Transactions: every account's transactions in one list, with an Account column and the register's filters
//! and sorting. A transaction is edited, cleared, split or deleted here, by the register's own code: while this
//! screen shows, the picked transaction is also the register's (`ui.sel`, with its account as `ui.id`).

use crate::controller::{ContextTarget, Intent, Request, Session, View};
use crate::format::{esc, fmt_date, money};
use crate::model::{Account, Filters, Txn};
use crate::register;

/// The accounts shown: the sidebar's (hidden ones only while they are shown there), closed ones included.
fn accounts(s: &Session) -> Vec<&Account> {
    s.book.accounts.iter().filter(|a| !a.hidden || s.ui.show_hidden).collect()
}

/// Oldest first, like a register, so the newest are at the bottom; or in the chosen column's order. The
/// transaction being edited stays even when the filters would hide it.
fn visible(s: &Session) -> Vec<(&Account, &Txn)> {
    let editing = s.ui.edit.as_ref().and_then(|e| e.id);
    let mut v: Vec<(usize, &Account, &Txn)> = accounts(s).into_iter().enumerate()
        .flat_map(|(i, a)| a.txns.iter().map(move |t| (i, a, t)))
        .filter(|(_, a, t)| s.ui.all_filters.shows(t, a, &s.today) || Some(t.id) == editing).collect();
    v.sort_by(|x, y| x.2.date.cmp(&y.2.date).then(x.0.cmp(&y.0)).then(x.2.id.cmp(&y.2.id)));
    let (col, back) = (s.ui.all_sort.0.as_str(), s.ui.all_sort.1);
    if col == "date" {
        if back {
            v.reverse();
        }
    } else {
        let key = |a: &Account, t: &Txn| if col == "acct" { (false, register::Key::S(a.name.to_lowercase())) } else { register::sort_key(col, t) };
        v.sort_by(|x, y| {
            let ((bx, kx), (by, ky)) = (key(x.1, x.2), key(y.1, y.2));
            bx.cmp(&by).then_with(|| if back { ky.cmp(&kx) } else { kx.cmp(&ky) })
        });
    }
    v.into_iter().map(|(_, a, t)| (a, t)).collect()
}

const SORTS: [&str; 7] = ["date", "acct", "payee", "cat", "out", "in", "clr"];

fn owner(s: &Session, id: i64) -> Option<String> {
    s.book.accounts.iter().find(|a| a.txn(id).is_some()).map(|a| a.id.clone())
}

fn focus_row(s: &mut Session) {
    if let Some(id) = s.ui.all_sel {
        s.focus(&format!(".register tr[data-id=\"{id}\"]"), false);
    }
}

/// Opens the transaction's register with it selected.
pub fn open_in_register(s: &mut Session, id: i64) {
    let Some(acct) = owner(s, id) else { return };
    register::open_account(s, &acct);
    s.ui.sel = Some(id);
    s.focus_row();
    s.reply().reveal = Some(format!(".register tr[data-id=\"{id}\"]"));
}

/// Makes the picked transaction the register's too, so the register's code acts on it.
fn pick(s: &mut Session) {
    if s.ui.edit.is_some() {
        return;
    }
    match s.ui.all_sel.and_then(|id| owner(s, id).map(|a| (a, id))) {
        Some((a, id)) => {
            s.ui.id = Some(a);
            s.ui.sel = Some(id);
        }
        None => {
            s.ui.all_sel = None;
            s.ui.sel = None;
        }
    }
}

/// Every intent while this screen shows: its own (selection, filters, sort, Go to), and the register's and the
/// menus' acting on the picked transaction. After a delete the next row in this list is picked.
pub fn handle(s: &mut Session, i: &Intent, req: &Request) -> bool {
    if s.ui.view != View::All {
        return false;
    }
    let target = match i {
        Intent::Edit { id: Some(id) } | Intent::OpenSplit { id: Some(id) } | Intent::ToggleCleared { id } | Intent::Unreconcile { id }
        | Intent::ContextMenu { on: ContextTarget::Txn(id) } => Some(*id),
        _ => None,
    };
    if let Some(id) = target {
        if s.blocked_by_edit() {
            return true;
        }
        s.ui.all_sel = Some(id);
    }
    pick(s);
    let before: Vec<i64> = visible(s).iter().map(|(_, t)| t.id).collect();
    let took = match i {
        Intent::Select { id } => {
            if !s.blocked_by_edit() {
                s.ui.all_sel = Some(*id);
                pick(s);
                focus_row(s);
            }
            true
        }
        Intent::Move { step } => {
            if !before.is_empty() && s.ui.edit.is_none() {
                let n = match s.ui.all_sel.and_then(|sel| before.iter().position(|&x| x == sel)) {
                    None if *step > 0 => 0,
                    None => before.len() - 1,
                    Some(i) => (i as i64 + step).clamp(0, before.len() as i64 - 1) as usize,
                };
                s.ui.all_sel = Some(before[n]);
                pick(s);
                focus_row(s);
            }
            true
        }
        Intent::Edit { id: None } => true,
        Intent::GoTo { id } => {
            if !s.blocked_by_edit() {
                open_in_register(s, *id);
            }
            true
        }
        Intent::Sort { col } => {
            if SORTS.contains(&col.as_str()) {
                let cur = &s.ui.all_sort;
                s.ui.all_sort = if cur.0 == *col { (col.clone(), !cur.1) } else { (col.clone(), false) };
                s.focus(&format!("[data-sort=\"{col}\"]"), false);
            }
            true
        }
        Intent::Filter { key } => {
            let v = req.fields.get(&format!("filter.{key}")).cloned().unwrap_or_default();
            s.ui.all_filters.set(key, &v);
            if key != "q" {
                s.focus(&format!("[name=\"filter.{key}\"]"), false);
            }
            true
        }
        Intent::ResetFilters => {
            s.ui.all_filters = Filters::default();
            true
        }
        Intent::ClearSearch => {
            s.ui.all_filters.q.clear();
            s.reply().values.insert("filter.q".into(), String::new());
            true
        }
        Intent::Menu { id } => {
            crate::menu::command(s, id, req);
            true
        }
        Intent::ContextMenu { on } => {
            crate::menu::context(s, on);
            true
        }
        _ => register::handle(s, i, req),
    };
    if s.ui.view == View::All {
        let gone = |s: &Session, id: i64| owner(s, id).is_none();
        if let Some(old) = s.ui.all_sel.filter(|&id| gone(s, id)) {
            let at = before.iter().position(|&x| x == old).unwrap_or(0);
            let next = before[at..].iter().chain(before[..at].iter().rev()).copied().find(|&id| !gone(s, id));
            s.ui.all_sel = next;
            pick(s);
            focus_row(s);
        } else {
            s.ui.all_sel = s.ui.sel.filter(|&id| !gone(s, id));
        }
    }
    took
}

fn on(i: &Intent) -> String {
    format!(" data-intent=\"{}\"", esc(&serde_json::to_string(i).unwrap()))
}

fn attr(name: &str, json: &impl serde::Serialize) -> String {
    format!(" {name}=\"{}\"", esc(&serde_json::to_string(json).unwrap()))
}

fn icon(id: &str) -> String {
    format!("<svg class=\"icon\" aria-hidden=\"true\"><use href=\"#i-{id}\"/></svg>")
}

fn row(s: &Session, a: &Account, t: &Txn) -> String {
    if s.ui.edit.as_ref().is_some_and(|e| e.id == Some(t.id)) {
        return crate::views::edit_rows(s, a, true);
    }
    let cur = s.ui.all_sel == Some(t.id);
    let tick = crate::views::tick(t, a.closed);
    let keys = attr("data-keys", &serde_json::json!({
        "ArrowDown": Intent::Move { step: 1 }, "ArrowUp": Intent::Move { step: -1 }, "Enter": Intent::Edit { id: Some(t.id) },
        "Delete": Intent::Delete, "Backspace": Intent::Delete,
    }));
    let memo = if t.memo.is_empty() { String::new() } else { format!("<span class=\"memo\">{}</span>", esc(&t.memo)) };
    format!("<tr data-id=\"{id}\" data-acct=\"{acct_id}\"{sel}{dbl}{keys}{ctx} aria-selected=\"{cur}\" tabindex=\"{tab}\">\
        <td class=\"col-clr\">{tick}</td><td>{date}</td>\
        <td class=\"clip\"><button class=\"cellbtn\" data-go{go} title=\"Open {acct} at this transaction\">{acct}</button></td>\
        <td class=\"clip\" title=\"{payee}\">{payee}{memo}</td><td class=\"clip\" title=\"{cat}\">{cat}</td>\
        <td class=\"num\">{out}</td><td class=\"num\">{inn}</td></tr>",
        id = t.id, acct_id = esc(&a.id), sel = on(&Intent::Select { id: t.id }),
        dbl = attr("data-dblintent", &Intent::Edit { id: Some(t.id) }), tab = if cur { 0 } else { -1 },
        ctx = attr("data-context", &ContextTarget::Txn(t.id)),
        date = fmt_date(&t.date, &s.today), go = on(&Intent::GoTo { id: t.id }),
        acct = esc(&a.name), payee = esc(&t.payee), cat = esc(&t.cat_text()),
        out = if t.amt < 0 { money(-t.amt, true) } else { String::new() },
        inn = if t.amt > 0 { money(t.amt, true) } else { String::new() })
}

/// The regions: the sheet, then its rows and count, which change as the search is typed without redrawing the box.
pub fn regions(s: &Session) -> [(String, String); 3] {
    let f = &s.ui.all_filters;
    let accts = accounts(s);
    let vis = visible(s);
    let opt = |cur: &str, value: &str, text: &str| format!("<option value=\"{value}\"{}>{text}</option>", if cur == value { " selected" } else { "" });
    let filter = |key: &str| format!(" name=\"filter.{key}\"{}", attr("data-change-intent", &Intent::Filter { key: key.into() }));
    let sel_ok = s.ui.all_sel.is_some_and(|id| vis.iter().any(|(a, t)| t.id == id && !a.closed)) && s.ui.edit.is_none();
    let th = |col: &str, class: &str, label: &str, name: &str| crate::views::sort_th(&s.ui.all_sort, col, class, label, name);
    let mut rows: String = vis.iter().map(|(a, t)| row(s, a, t)).collect();
    if vis.is_empty() {
        rows = if f.active() {
            format!("<tr class=\"empty\"><td colspan=\"7\">No transactions match these filters. \
                <button class=\"linkbtn\" data-reset{}>Reset Filters</button></td></tr>", on(&Intent::ResetFilters))
        } else {
            "<tr class=\"empty\"><td colspan=\"7\">No transactions yet. Open an account on the left to type one in.</td></tr>".into()
        };
    }
    let head = format!(r#"<header class="sheet-head">
      <div><h1>All Transactions</h1><div class="sub">{n} accounts · Double-click a transaction to change it here. Go to Register opens its account.</div></div>
      <div class="headbal" id="all-count"></div>
    </header>
    <div class="filters" role="search" aria-label="Filter all transactions">
      <label class="control select"><span class="sr">Dates</span><select{fdate}>
        {d1}{d2}{d3}{d4}{d5}</select>{down}</label>
      <label class="control select"><span class="sr">Transaction type</span><select{ftype}>
        {t1}{t2}{t3}</select>{down}</label>
      <label class="control select"><span class="sr">Status</span><select{fstatus}>
        {s1}{s2}{s3}{s4}{s5}<optgroup label="Downloads">{s6}</optgroup></select>{down}</label>
      <button class="linkbtn" data-reset{reset}{reset_hidden}>Reset Filters</button>
      <label class="control search">{search}<input type="search" name="filter.q" value="{q}"{qin}{qkeys}
        placeholder="Search payee, category, amount" aria-label="Search all transactions"></label>
    </div>
    <div class="table-wrap">
      <table class="register all-txns" aria-label="All transactions">
        <colgroup><col class="w-clr"><col class="w-date"><col class="w-cat"><col><col class="w-cat"><col class="w-bal"><col class="w-bal"></colgroup>
        <thead><tr>{h_clr}{h_date}
          {h_acct}{h_payee}{h_cat}
          {h_out}{h_in}</tr></thead>
        <tbody id="rows"{idle}></tbody>
      </table>
    </div>
    <footer class="toolbar" aria-label="Actions">
      <button class="btn" data-act="edit"{edit}{off}>Edit</button>
      <button class="btn" data-act="split"{split}{off}>Split…</button>
      <button class="btn" data-act="delete"{del}{off}>Delete</button>
      <button class="btn" data-act="go"{go}{go_off}>Go to Register</button>
      <span class="msg" id="msg" role="status" aria-live="polite"></span>
    </footer>"#,
        n = accts.len(), down = icon("down"), search = icon("search"),
        fdate = filter("date"), ftype = filter("type"), fstatus = filter("status"),
        d1 = opt(&f.date, "all", "All Dates"), d2 = opt(&f.date, "month", "This Month"),
        d3 = opt(&f.date, "lastmonth", "Last Month"), d4 = opt(&f.date, "last30", "Last 30 Days"), d5 = opt(&f.date, "year", "This Year"),
        t1 = opt(&f.kind, "all", "Any Type"), t2 = opt(&f.kind, "out", "Money out"), t3 = opt(&f.kind, "in", "Money in"),
        s1 = opt(&f.status, "any", "Any Status"), s2 = opt(&f.status, "unc", "Uncleared"), s3 = opt(&f.status, "clr", "Cleared"),
        s4 = opt(&f.status, "rec", "Reconciled"), s5 = opt(&f.status, "uncat", "Uncategorized"), s6 = opt(&f.status, "unrev", "Not Reviewed"),
        reset = on(&Intent::ResetFilters), reset_hidden = if f.active() { "" } else { " hidden" },
        q = esc(&f.q), qin = attr("data-input-intent", &Intent::Filter { key: "q".into() }),
        qkeys = attr("data-keys", &serde_json::json!({ "Escape": Intent::ClearSearch })),
        idle = attr("data-idle-keys", &serde_json::json!({ "ArrowDown": Intent::Move { step: 1 }, "ArrowUp": Intent::Move { step: -1 } })),
        edit = on(&Intent::Edit { id: s.ui.all_sel }), split = on(&Intent::OpenSplit { id: s.ui.all_sel }), del = on(&Intent::Delete),
        h_clr = th("clr", "col-clr", "<abbr title=\"Cleared\">Clr</abbr>", "Cleared"), h_date = th("date", "", "Date", "Date"),
        h_acct = th("acct", "", "Account", "Account"), h_payee = th("payee", "", "Payee", "Payee"),
        h_cat = th("cat", "", "Category", "Category"), h_out = th("out", "num", "Money out", "Money out"),
        h_in = th("in", "num", "Money in", "Money in"),
        go = s.ui.all_sel.map(|id| on(&Intent::GoTo { id })).unwrap_or_default(),
        off = if sel_ok { "" } else { " disabled" },
        go_off = if s.ui.all_sel.is_some_and(|id| vis.iter().any(|(_, t)| t.id == id)) && s.ui.edit.is_none() { "" } else { " disabled" });
    let count = format!("<b class=\"num\">{}</b><span>{} shown</span>", vis.len(), if vis.len() == 1 { "transaction" } else { "transactions" });
    [("sheet".into(), head), ("sheet/rows".into(), rows), ("sheet/all-count".into(), count)]
}

#[cfg(test)]
mod tests {
    use crate::controller::tests::{go, sample};
    use crate::controller::{Intent, View};

    use crate::controller::tests::with;
    use crate::controller::ContextTarget;

    fn all(s: &mut crate::controller::Session) -> Vec<(String, i64)> {
        go(s, Intent::Open { view: View::All });
        super::visible(s).iter().map(|(a, t)| (a.id.clone(), t.id)).collect()
    }

    #[test]
    fn every_account_in_date_order_and_return_edits_right_here() {
        let mut s = sample();
        let vis = all(&mut s);
        let shown: usize = s.book.accounts.iter().filter(|a| !a.hidden).map(|a| a.txns.len()).sum();
        assert_eq!(vis.len(), shown);
        assert!(super::visible(&s).windows(2).all(|w| w[0].1.date <= w[1].1.date));
        let (a, t) = vis.iter().find(|(a, _)| a == "visa").cloned().unwrap();
        go(&mut s, Intent::Edit { id: Some(t) });
        assert_eq!((s.ui.view, s.ui.id.as_deref(), s.ui.edit.as_ref().and_then(|e| e.id)), (View::All, Some(a.as_str()), Some(t)));
        with(&mut s, Intent::SaveEdit, &[("edit.memo", "gift"), ("edit.num", "77")]);
        let txn = s.book.acct(&a).unwrap().txn(t).unwrap();
        assert_eq!((txn.memo.as_str(), txn.num.as_str(), s.ui.view, s.ui.all_sel), ("gift", "77", View::All, Some(t)));
    }

    #[test]
    fn ticks_delete_and_menus_act_on_the_row_in_its_own_account() {
        let mut s = sample();
        let vis = all(&mut s);
        let (a, t) = vis.iter().find(|(a, t)| a == "visa" && s.book.acct(a).unwrap().txn(*t).unwrap().clr.is_empty()).cloned().unwrap();
        go(&mut s, Intent::ToggleCleared { id: t });
        assert_eq!(s.book.acct(&a).unwrap().txn(t).unwrap().clr, "c");
        assert_eq!(s.ui.all_sel, Some(t));

        let r = go(&mut s, Intent::ContextMenu { on: ContextTarget::Txn(t) });
        let items: Vec<String> = r.menu.unwrap().into_iter().map(|(id, _)| id).collect();
        assert!(items.contains(&"txn-goto".into()) && items.contains(&"txn-delete".into()) && !items.contains(&"txn-schedule".into()));
        assert!(!crate::menu::off(&s).contains(&"txn-edit".to_string()));

        let at = vis.iter().position(|x| x.1 == t).unwrap();
        go(&mut s, Intent::Menu { id: "txn-delete".into() });
        assert!(s.book.acct(&a).unwrap().txn(t).is_none());
        assert_eq!(s.ui.all_sel, Some(vis[at + 1].1), "the next row in this list is picked, whatever its account");
        assert_eq!(s.ui.view, View::All);

        go(&mut s, Intent::Menu { id: "txn-goto".into() });
        assert_eq!((s.ui.view, s.ui.id.as_deref(), s.ui.sel), (View::Account, Some(vis[at + 1].0.as_str()), Some(vis[at + 1].1)));
    }

    #[test]
    fn a_closed_accounts_row_says_how_to_change_it() {
        let mut s = sample();
        let vis = all(&mut s);
        let (a, t) = vis.iter().find(|(a, _)| s.book.acct(a).unwrap().closed).cloned().expect("the sample has a closed account");
        go(&mut s, Intent::Edit { id: Some(t) });
        assert!(s.ui.edit.is_none());
        let name = s.book.acct(&a).unwrap().name.clone();
        assert_eq!(s.ui.msg.as_ref().unwrap().text, format!("{name} is closed. Open it and click Reopen account to make changes."));
    }

    #[test]
    fn sorts_by_account_with_dates_kept_inside_each() {
        let mut s = sample();
        all(&mut s);
        go(&mut s, Intent::Sort { col: "acct".into() });
        let v = super::visible(&s);
        assert!(v.windows(2).all(|w| w[0].0.name.to_lowercase() < w[1].0.name.to_lowercase()
            || (w[0].0.id == w[1].0.id && w[0].1.date <= w[1].1.date)));
        go(&mut s, Intent::Sort { col: "acct".into() });
        assert!(super::visible(&s).windows(2).all(|w| w[0].0.name.to_lowercase() >= w[1].0.name.to_lowercase()));
        assert_eq!(s.ui.sort.0, "date", "the register keeps its own sort");
    }

    #[test]
    fn filters_are_its_own() {
        let mut s = sample();
        s.ui.filters.status = "rec".into();
        go(&mut s, Intent::Open { view: View::All });
        assert_eq!(s.ui.all_filters.status, "any");
        s.ui.all_filters.q = "kroger".into();
        assert!(super::visible(&s).iter().all(|(_, t)| t.payee.to_lowercase().contains("kroger")));
    }

    #[test]
    fn while_a_row_is_open_for_editing_other_rows_wait() {
        let mut s = sample();
        let vis = all(&mut s);
        let open_row = |s: &crate::controller::Session| s.ui.edit.as_ref().and_then(|e| e.id);
        let (_, first) = vis.iter().find(|(a, _)| !s.book.acct(a).unwrap().closed).cloned().unwrap();
        go(&mut s, Intent::Select { id: first });
        go(&mut s, Intent::Edit { id: Some(first) });
        assert_eq!(open_row(&s), Some(first));
        let other = vis.iter().map(|(_, t)| *t).find(|&t| t != first).unwrap();
        go(&mut s, Intent::Edit { id: Some(other) });
        go(&mut s, Intent::Move { step: 1 });
        go(&mut s, Intent::Edit { id: None });
        assert_eq!((open_row(&s), s.ui.all_sel), (Some(first), Some(first)));
    }

    #[test]
    fn an_unknown_column_doesnt_change_the_sort() {
        let mut s = sample();
        all(&mut s);
        let sort = s.ui.all_sort.clone();
        go(&mut s, Intent::Sort { col: "colour".into() });
        assert_eq!(s.ui.all_sort, sort);
    }

    #[test]
    fn with_no_transactions_it_says_where_to_type_one() {
        let mut s = sample();
        for a in &mut s.book.accounts {
            a.txns.clear();
        }
        go(&mut s, Intent::Open { view: View::All });
        assert!(super::regions(&s).iter().any(|(_, h)| h.contains("No transactions yet. Open an account on the left to type one in.")));
    }
}
