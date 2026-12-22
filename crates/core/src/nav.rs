//! Where the window is: which screen, and on the register which account and transaction. Each move says what it
//! leaves behind. None leaves a transaction half typed: while one is, the move is refused with a word why.

use crate::controller::{Session, View};
use crate::model::Filters;

impl Session {
    /// Shows a screen, dropping the message about the one before. False when a half-typed transaction holds it.
    pub fn show(&mut self, v: View) -> bool {
        if self.blocked_by_edit() {
            return false;
        }
        self.ui.view = v;
        self.ui.msg = None;
        true
    }

    /// Opens an account's register whole: no filters, nothing picked. With no account, the first one opens.
    pub fn open_account(&mut self, acct: Option<&str>) -> bool {
        if !self.show(View::Account) {
            return false;
        }
        self.ui.id = acct.map(str::to_string);
        self.ui.reg.sel = None;
        self.ui.reg.filters = Filters::default();
        true
    }

    /// Opens the register of the account that holds transaction `id`, with it picked and in view.
    pub fn open_txn(&mut self, acct: &str, id: i64) {
        if self.open_account(Some(acct)) {
            self.list_mut().sel = Some(id);
            self.focus_row();
            self.reply().reveal = Some(format!(".register tr[data-id=\"{id}\"]"));
        }
    }
}

#[cfg(test)]
mod tests;
