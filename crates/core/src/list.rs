//! The transaction list behind the register and All Transactions: one list with two scopes. The register's scope is
//! the current account; All's is every account the sidebar shows. Which `ListState` is live (selection, filters,
//! sort), the rows, the picked transaction and the intents that act on the list itself are the same for both.
//! What a screen does to the picked transaction (edit, clear, delete) is `register`'s, in either scope.

use crate::controller::{Col, Intent, ListState, Request, Session, Sort, View};
use crate::model::{Account, Filters, Txn};

/// Which accounts the list holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scope {
    /// The current account's register.
    Register,
    /// All Transactions: every account the sidebar shows.
    All,
}

impl Session {
    /// All Transactions' scope on that screen, the register's everywhere else.
    pub fn scope(&self) -> Scope {
        if self.ui.view == View::All {
            Scope::All
        } else {
            Scope::Register
        }
    }

    pub fn list(&self) -> &ListState {
        match self.scope() {
            Scope::All => &self.ui.all,
            Scope::Register => &self.ui.reg,
        }
    }

    pub fn list_mut(&mut self) -> &mut ListState {
        match self.scope() {
            Scope::All => &mut self.ui.all,
            Scope::Register => &mut self.ui.reg,
        }
    }
}

/// The accounts whose transactions the list holds.
pub fn accounts(s: &Session) -> Vec<&Account> {
    match s.scope() {
        Scope::All => s.book.accounts.iter().filter(|a| !a.hidden || s.ui.show_hidden).collect(),
        Scope::Register => s.cur().into_iter().collect(),
    }
}

/// Puts rows already in date order into the sort's order.
pub(crate) fn order<T>(v: &mut [T], sort: Sort, key: impl Fn(&T) -> (bool, Key)) {
    if sort.col == Col::Date {
        if sort.back {
            v.reverse();
        }
        return;
    }
    v.sort_by(|x, y| {
        let ((bx, kx), (by, ky)) = (key(x), key(y));
        bx.cmp(&by).then_with(|| if sort.back { ky.cmp(&kx) } else { kx.cmp(&ky) })
    });
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Key {
    N(i64),
    S(String),
}

/// (blank, key): blank cells sort last either way; ties keep date order.
fn sort_key(col: Col, a: &Account, t: &Txn) -> (bool, Key) {
    let text = |x: &str| (x.is_empty(), Key::S(x.to_lowercase()));
    match col {
        Col::Num => match t.num.trim().parse::<i64>() {
            Ok(n) => (false, Key::N(n)),
            Err(_) => text(t.num.trim()),
        },
        Col::Payee => text(&t.payee),
        Col::Cat => text(&t.cat_text()),
        Col::Out => (t.amt >= 0, Key::N(-t.amt)),
        Col::In => (t.amt <= 0, Key::N(t.amt)),
        Col::Date => (false, Key::N(0)),
        Col::Acct => (false, Key::S(a.name.to_lowercase())),
        Col::Clr => (false, Key::N(t.clr as i64)),
    }
}

/// The columns the screen has: All has the Account column and no Check #, the register the reverse.
fn sortable(scope: Scope, col: Col) -> bool {
    match col {
        Col::Acct => scope == Scope::All,
        Col::Num => scope == Scope::Register,
        _ => true,
    }
}

/// The transactions the filters show, with the one being edited always kept. A register is in date order as the
/// book keeps it; All merges accounts oldest first, then by account, then by when they were made. Then the sort.
pub fn rows(s: &Session) -> Vec<(&Account, &Txn)> {
    let editing = s.ui.edit.as_ref().and_then(|e| e.id);
    let l = s.list();
    let mut v: Vec<(usize, &Account, &Txn)> = accounts(s)
        .into_iter()
        .enumerate()
        .flat_map(|(i, a)| a.txns.iter().map(move |t| (i, a, t)))
        .filter(|(_, a, t)| l.filters.shows(t, a, &s.today) || Some(t.id) == editing)
        .collect();
    if s.scope() == Scope::All {
        v.sort_by(|x, y| x.2.date.cmp(&y.2.date).then(x.0.cmp(&y.0)).then(x.2.id.cmp(&y.2.id)));
    }
    order(&mut v, l.sort, |&(_, a, t)| sort_key(l.sort.col, a, t));
    v.into_iter().map(|(_, a, t)| (a, t)).collect()
}

pub(crate) fn ids(s: &Session) -> Vec<i64> {
    rows(s).iter().map(|(_, t)| t.id).collect()
}

/// Whether the filters show this transaction on the screen that is up.
pub fn shown(s: &Session, id: i64) -> bool {
    rows(s).iter().any(|(_, t)| t.id == id)
}

/// The account holding transaction `id`, anywhere in the book.
pub fn owner(s: &Session, id: i64) -> Option<usize> {
    s.book.accounts.iter().position(|a| a.txn(id).is_some())
}

/// The account index of a row of this list: the register's rows are all the current account's, All's are found.
pub fn account_of(s: &Session, id: i64) -> Option<usize> {
    match s.scope() {
        Scope::All => owner(s, id),
        Scope::Register => s.cur_index(),
    }
}

/// The picked transaction as (account index, id), if it is still in its account.
pub fn picked(s: &Session) -> Option<(usize, i64)> {
    let id = s.list().sel?;
    let ai = account_of(s, id)?;
    s.book.accounts[ai].txn(id).map(|_| (ai, id))
}

/// The picked transaction when the filters show it too.
pub fn picked_shown(s: &Session) -> Option<(usize, i64)> {
    picked(s).filter(|&(_, id)| shown(s, id))
}

/// What to say instead of changing a closed account.
pub fn closed_note(s: &Session, a: &Account) -> String {
    match s.scope() {
        Scope::All => format!("{} is closed. Open it and click Reopen account to make changes.", a.name),
        Scope::Register => "This account is closed. Click Reopen account above to make changes.".into(),
    }
}

/// After the picked row went (`before` is the list's ids as they were): pick the next row, else the one before.
pub fn reselect(s: &mut Session, before: &[i64]) {
    let gone = |s: &Session, id: i64| owner(s, id).is_none();
    let Some(old) = s.list().sel.filter(|&id| gone(s, id)) else { return };
    let at = before.iter().position(|&x| x == old).unwrap_or(0);
    let next = before[at..].iter().chain(before[..at].iter().rev()).copied().find(|&id| !gone(s, id));
    s.list_mut().sel = next;
}

/// The intents that act on the list itself, whichever scope is live.
pub fn handle(s: &mut Session, i: &Intent, req: &Request) -> bool {
    match i {
        Intent::Select { id } => {
            if !s.blocked_by_edit() {
                s.list_mut().sel = Some(*id);
                s.focus_row();
            }
        }
        Intent::Move { step } => move_sel(s, *step),
        Intent::Sort { col } => {
            if sortable(s.scope(), *col) {
                s.list_mut().sort.click(*col);
                s.focus(&format!("[data-sort=\"{}\"]", col.name()), false);
            }
        }
        Intent::Filter { key } => {
            let v = req.fields.get(&format!("filter.{key}")).cloned().unwrap_or_default();
            s.list_mut().filters.set(key, &v);
            if key != "q" {
                s.focus(&format!("[name=\"filter.{key}\"]"), false);
            }
        }
        Intent::ResetFilters => s.list_mut().filters = Filters::default(),
        Intent::ClearSearch => {
            s.list_mut().filters.q.clear();
            s.reply().values.insert("filter.q".into(), String::new());
        }
        _ => return false,
    }
    true
}

fn move_sel(s: &mut Session, step: i64) {
    let ids = ids(s);
    if ids.is_empty() {
        return;
    }
    let n = match s.list().sel.and_then(|sel| ids.iter().position(|&x| x == sel)) {
        None if step > 0 => 0,
        None => ids.len() - 1,
        Some(i) => (i as i64 + step).clamp(0, ids.len() as i64 - 1) as usize,
    };
    s.list_mut().sel = Some(ids[n]);
    s.focus_row();
}

#[cfg(test)]
mod tests;
