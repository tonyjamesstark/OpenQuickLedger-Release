use crate::controller::{Intent, View, EDITING};
use crate::testkit::{go, sample, with};

#[test]
fn no_screen_opens_while_a_transaction_is_half_typed() {
    let mut s = sample();
    let rid = s.book.reminders.iter().find(|r| r.payee == "City Water").unwrap().id;
    go(&mut s, Intent::BillEnter { id: rid });
    with(&mut s, Intent::FormSubmit, &[]);
    let eid = s.book.entered.last().unwrap().id;
    go(&mut s, Intent::OpenAccount { id: "chk".into() });
    go(&mut s, Intent::Edit { id: None });
    for i in [Intent::RepOpen { id: "payee".into() }, Intent::BillGoto { id: eid }, Intent::Open { view: View::Bills }]
    {
        go(&mut s, i);
        assert_eq!((s.ui.view, s.ui.edit.is_some()), (View::Account, true));
        assert_eq!(s.ui.msg.as_ref().map(|m| m.text.as_str()), Some(EDITING));
    }
}
