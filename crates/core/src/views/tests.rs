use super::*;
use crate::testkit::{go, sample};

fn region(s: &Session, id: &str) -> String {
    render(s).into_iter().find(|(k, _)| k == id).map(|(_, h)| h).unwrap_or_default()
}

#[test]
fn details_show_the_check_number_and_what_the_bank_said() {
    let mut s = sample();
    let ai = s.cur_index().unwrap();
    let t = s.book.accounts[ai].txns.iter_mut().rev().find(|t| t.split.is_none() && t.link.is_none()).unwrap();
    (t.num, t.bank, t.dl, t.unrev) = ("1043".into(), Some("CHECK 1043 <PAID>".into()), Some(1), Some("new".into()));
    let id = t.id;
    go(&mut s, Intent::Select { id });
    go(&mut s, Intent::ToggleDetails);
    let h = region(&s, "sheet/details");
    for want in ["Check #", "1043", "From the bank", "Bank’s description", "CHECK 1043 &lt;PAID&gt;", "Not yet"] {
        assert!(h.contains(want), "{want} in {h}");
    }
}

#[test]
fn with_no_account_open_the_register_says_to_choose_one() {
    let mut s = sample();
    s.ui.id = None;
    assert!(region(&s, "sheet").contains("No account open"));
}

#[test]
fn the_heading_names_the_last_reconcile_and_ignores_one_it_cant_read() {
    let mut s = sample();
    go(&mut s, Intent::OpenAccount { id: "visa".into() });
    assert!(region(&s, "sheet").contains("last reconciled to the"));
    let ai = s.cur_index().unwrap();
    s.book.accounts[ai].extra.insert("lastRec".into(), 5.into());
    assert!(!region(&s, "sheet").contains("last reconciled"));
}
