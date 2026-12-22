//! All Transactions: the transaction list (`list`) with every shown account as its scope, and an Account column.
//! A transaction is edited, cleared, split or deleted here by the register's own code, in its own account.

use crate::controller::{Col, ContextTarget, Intent, Session};
use crate::format::{esc, fmt_date, money};
use crate::model::{Account, Txn};
use crate::views::{attr, filter_bar, on};

/// Opens the transaction's register with it selected.
pub fn open_in_register(s: &mut Session, id: i64) {
    let Some(ai) = crate::list::owner(s, id) else { return };
    let acct = s.book.accounts[ai].id.clone();
    s.open_txn(&acct, id);
}

/// What only this screen does. There is no New here, and the pick stays put while a row is open (the register's
/// has always moved, unseen, behind its open row).
pub fn handle(s: &mut Session, i: &Intent) -> bool {
    s.ui.view == crate::controller::View::All
        && match i {
            Intent::Edit { id: None } => true,
            Intent::Move { .. } => s.ui.edit.is_some(),
            _ => false,
        }
}

fn row(s: &Session, a: &Account, t: &Txn) -> String {
    if s.ui.edit.as_ref().is_some_and(|e| e.id == Some(t.id)) {
        return crate::views::edit_rows(s, a, true);
    }
    let cur = s.list().sel == Some(t.id);
    let tick = crate::views::tick(t, a.closed);
    let keys = attr(
        "data-keys",
        &serde_json::json!({
            "ArrowDown": Intent::Move { step: 1 }, "ArrowUp": Intent::Move { step: -1 }, "Enter": Intent::Edit { id: Some(t.id) },
            "Delete": Intent::Delete, "Backspace": Intent::Delete,
        }),
    );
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
    let f = &s.list().filters;
    let vis = crate::list::rows(s);
    let sel = s.list().sel;
    let sel_ok = sel.is_some_and(|id| vis.iter().any(|(a, t)| t.id == id && !a.closed)) && s.ui.edit.is_none();
    let th =
        |col: Col, class: &str, label: &str, name: &str| crate::views::sort_th(s.list().sort, col, class, label, name);
    let mut rows: String = vis.iter().map(|(a, t)| row(s, a, t)).collect();
    if vis.is_empty() {
        rows = if f.active() {
            format!(
                "<tr class=\"empty\"><td colspan=\"7\">No transactions match these filters. \
                <button class=\"linkbtn\" data-reset{}>Reset Filters</button></td></tr>",
                on(&Intent::ResetFilters)
            )
        } else {
            "<tr class=\"empty\"><td colspan=\"7\">No transactions yet. Open an account on the left to type one in.</td></tr>".into()
        };
    }
    let head = format!(
        r#"<header class="sheet-head">
      <div><h1>All Transactions</h1><div class="sub">{n} accounts · Double-click a transaction to change it here. Go to Register opens its account.</div></div>
      <div class="headbal" id="all-count"></div>
    </header>
    {filters}
    <div class="table-wrap">
      <table class="register all-txns" aria-label="All transactions">
        <colgroup><col class="w-clr"><col class="w-date"><col class="w-acct"><col><col class="w-cat"><col class="w-bal"><col class="w-bal"></colgroup>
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
        n = crate::list::accounts(s).len(),
        filters = filter_bar(s, None),
        idle = attr(
            "data-idle-keys",
            &serde_json::json!({ "ArrowDown": Intent::Move { step: 1 }, "ArrowUp": Intent::Move { step: -1 } })
        ),
        edit = on(&Intent::Edit { id: sel }),
        split = on(&Intent::OpenSplit { id: sel }),
        del = on(&Intent::Delete),
        h_clr = th(Col::Clr, "col-clr", "<abbr title=\"Cleared\">Clr</abbr>", "Cleared"),
        h_date = th(Col::Date, "", "Date", "Date"),
        h_acct = th(Col::Acct, "", "Account", "Account"),
        h_payee = th(Col::Payee, "", "Payee", "Payee"),
        h_cat = th(Col::Cat, "", "Category", "Category"),
        h_out = th(Col::Out, "num", "Money out", "Money out"),
        h_in = th(Col::In, "num", "Money in", "Money in"),
        go = sel.map(|id| on(&Intent::GoTo { id })).unwrap_or_default(),
        off = if sel_ok { "" } else { " disabled" },
        go_off = if sel.is_some_and(|id| vis.iter().any(|(_, t)| t.id == id)) && s.ui.edit.is_none() {
            ""
        } else {
            " disabled"
        }
    );
    let count = format!(
        "<b class=\"num\">{}</b><span>{} shown</span>",
        vis.len(),
        if vis.len() == 1 { "transaction" } else { "transactions" }
    );
    [("sheet".into(), head), ("sheet/rows".into(), rows), ("sheet/all-count".into(), count)]
}

#[cfg(test)]
mod tests;
