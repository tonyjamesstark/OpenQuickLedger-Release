use super::*;

#[test]
fn a_bill_on_the_31st_returns_to_the_31st() {
    let mut r = Reminder {
        anchor: None,
        qid: None,
        id: 1,
        payee: "Rent".into(),
        amt: -1,
        acct: "chk".into(),
        cat: String::new(),
        repeat: "monthly".into(),
        next: "2026-01-31".into(),
        split: None,
        extra: Default::default(),
    };
    set_anchor(&mut r);
    let mut seen = vec![];
    for _ in 0..4 {
        r.next = advance_reminder(&r).unwrap();
        seen.push(r.next.clone());
    }
    assert_eq!(seen, ["2026-02-28", "2026-03-31", "2026-04-30", "2026-05-31"]);
    r.repeat = "yearly".into();
    r.next = "2024-02-29".into();
    set_anchor(&mut r);
    let mut seen = vec![];
    for _ in 0..4 {
        r.next = advance_reminder(&r).unwrap();
        seen.push(r.next.clone());
    }
    assert_eq!(seen, ["2025-02-28", "2026-02-28", "2027-02-28", "2028-02-29"]);
    r.anchor = None;
    r.next = "2026-02-28".into();
    assert_eq!(advance_reminder(&r).as_deref(), Some("2027-02-28"), "an old book falls back to the next date's day");
}

#[test]
fn a_bill_is_not_paid_from_a_closed_account() {
    use crate::testkit::{go, with};
    let mut s = crate::testkit::sample();
    let r = s.book.reminders.iter_mut().find(|r| r.payee == "City Water").unwrap();
    r.acct = "cu".into();
    let (rid, next) = (r.id, r.next.clone());
    let n = s.book.acct("cu").unwrap().txns.len();
    go(&mut s, Intent::BillEnter { id: rid });
    with(&mut s, Intent::FormSubmit, &[]);
    let f = s.ui.form.as_ref().unwrap();
    assert_eq!(f.err, "Credit Union Checking is closed. Reopen it first, or choose another account.");
    assert_eq!(s.book.acct("cu").unwrap().txns.len(), n);
    assert_eq!(s.book.reminders.iter().find(|r| r.id == rid).unwrap().next, next);
    with(&mut s, Intent::FormSubmit, &[("form.acct", "chk")]);
    assert!(s.ui.form.is_none());
    assert_eq!(s.book.acct("cu").unwrap().txns.len(), n);
}

#[test]
fn a_bill_is_not_paid_by_a_transfer_into_a_closed_account() {
    use crate::testkit::{go, with};
    let mut s = crate::testkit::sample();
    let rid = s.book.reminders.iter().find(|r| r.payee == "City Water").unwrap().id;
    let n = s.book.acct("cu").unwrap().txns.len();
    go(&mut s, Intent::BillEnter { id: rid });
    with(&mut s, Intent::FormSubmit, &[("form.cat", "Transfer: Credit Union Checking")]);
    let f = s.ui.form.as_ref().expect("the form stays open");
    assert_eq!(f.err, "Credit Union Checking is closed. Reopen it first, or choose another account.");
    assert_eq!(s.book.acct("cu").unwrap().txns.len(), n);
}

#[test]
fn a_split_bill_is_not_paid_by_a_transfer_line_into_a_closed_account() {
    use crate::model::Line;
    use crate::testkit::{go, with};
    let mut s = crate::testkit::sample();
    let r = s.book.reminders.iter_mut().find(|r| r.payee == "City Water").unwrap();
    let line =
        |cat: &str, amt| Line { cat: cat.into(), memo: String::new(), amt, link: None, extra: Default::default() };
    r.split = Some(vec![line("Utilities", r.amt - 1000), line("Transfer: Credit Union Checking", 1000)]);
    let rid = r.id;
    let n = s.book.acct("cu").unwrap().txns.len();
    go(&mut s, Intent::BillEnter { id: rid });
    with(&mut s, Intent::FormSubmit, &[]);
    let f = s.ui.form.as_ref().expect("the form stays open");
    assert_eq!(f.err, "Credit Union Checking is closed. Reopen it first, or choose another account.");
    assert_eq!(s.book.acct("cu").unwrap().txns.len(), n);
}

#[test]
fn every_repeat_steps_by_its_own_length() {
    assert_eq!(advance("2026-12-10", "weekly").as_deref(), Some("2026-12-17"));
    assert_eq!(advance("2026-12-10", "biweekly").as_deref(), Some("2026-12-24"));
    assert_eq!(advance("2026-12-10", "monthly").as_deref(), Some("2027-01-10"));
    assert_eq!(advance("2026-12-10", "quarterly").as_deref(), Some("2027-03-10"));
    assert_eq!(advance("2026-12-10", "semiannual").as_deref(), Some("2027-06-10"));
    assert_eq!(advance("2026-12-10", "yearly").as_deref(), Some("2027-12-10"));
}

#[test]
fn a_new_or_moved_reminder_sets_its_anchor_day() {
    let mut s = crate::testkit::sample();
    let go = crate::testkit::go;
    go(&mut s, Intent::BillNew);
    let f = [
        ("form.payee", "Gym"),
        ("form.amt", "20.00"),
        ("form.acct", "chk"),
        ("form.repeat", "monthly"),
        ("form.next", "1/31/2027"),
    ];
    crate::testkit::with(&mut s, Intent::FormSubmit, &f);
    let r = s.book.reminders.iter().find(|r| r.payee == "Gym").unwrap().clone();
    assert_eq!(anchor(&r), 31);
    let rid = r.id;
    go(&mut s, Intent::BillEdit { id: rid });
    let f = [
        ("form.payee", "Gym"),
        ("form.amt", "20.00"),
        ("form.acct", "chk"),
        ("form.repeat", "monthly"),
        ("form.next", "2/15/2027"),
    ];
    crate::testkit::with(&mut s, Intent::FormSubmit, &f);
    let r = s.book.reminders.iter().find(|r| r.id == rid).unwrap();
    assert_eq!(anchor(r), 15);
}

#[test]
fn months_keep_the_day_or_end_the_month() {
    assert_eq!(add_months("2026-01-31", 1), "2026-02-28");
    assert_eq!(add_months("2026-12-06", 1), "2027-01-06");
    assert_eq!(advance("2026-11-30", "quarterly").as_deref(), Some("2027-02-28"));
    assert_eq!(advance("2026-12-01", "once"), None);
}

#[test]
fn paid_with_a_new_amount_for_the_future() {
    use crate::testkit::{go, sample, with};
    let mut s = sample();
    let rid = s.book.reminders.iter().find(|r| r.payee == "City Water").unwrap().id;
    go(&mut s, Intent::BillEnter { id: rid });
    assert_eq!(s.ui.form.as_ref().unwrap().val("date"), "12/10/2026");
    with(&mut s, Intent::FormSubmit, &[("form.amt", "71.25"), ("form.future", "true")]);
    assert_eq!(
        s.ui.msg.as_ref().unwrap().text,
        "Marked “City Water” as paid, 71.25, in Acme Checking. Next due Jan 6, 2027."
    );
    let r = s.book.reminders.iter().find(|r| r.id == rid).unwrap();
    assert_eq!((r.amt, r.next.as_str()), (-7125, "2027-01-06"));
    go(&mut s, Intent::BillSkip { id: rid });
    assert_eq!(s.book.reminders.iter().find(|r| r.id == rid).unwrap().next, "2027-02-06");
}

use crate::testkit::{go, sample, with};

fn menu(s: &mut Session, id: &str) {
    go(s, Intent::Menu { id: id.into() });
}

#[test]
fn a_one_time_bill_is_gone_once_skipped() {
    let mut s = sample();
    let rid = s.book.reminders[0].id;
    s.book.reminders[0].repeat = "once".into();
    go(&mut s, Intent::BillSkip { id: rid });
    assert!(s.book.reminders.iter().all(|r| r.id != rid));
}

#[test]
fn a_reminder_needs_an_account_to_pay_from() {
    let mut s = sample();
    s.book.accounts.clear();
    menu(&mut s, "bill-new");
    assert!(s.ui.form.is_none());
    assert_eq!(s.ui.msg.as_ref().unwrap().text, "Add an account first: the reminder needs one to pay from.");
}

#[test]
fn mark_as_paid_needs_bills_open_and_a_bill_waiting() {
    let mut s = sample();
    menu(&mut s, "bill-paid");
    assert_eq!(s.ui.msg.as_ref().unwrap().text, "Open Bills first, then choose the bill to mark as paid.");
    menu(&mut s, "view-bills");
    s.book.reminders.clear();
    menu(&mut s, "bill-paid");
    assert!(s.ui.form.is_none());
    assert_eq!(s.ui.msg.as_ref().unwrap().text, "No bills are waiting.");
}

#[test]
fn paying_a_bill_refuses_a_bad_date_or_a_transfer_to_its_own_account() {
    let mut s = sample();
    let rid = s.book.reminders.iter().find(|r| r.payee == "City Water").unwrap().id;
    go(&mut s, Intent::BillEnter { id: rid });
    let r = with(&mut s, Intent::FormSubmit, &[("form.date", "12/40/2026")]);
    assert_eq!(s.ui.form.as_ref().unwrap().err, "Type the date as month/day/year, for example 12/10/2026.");
    assert_eq!(r.invalid.as_deref(), Some("form.date"));
    let r = with(&mut s, Intent::FormSubmit, &[("form.date", "12/10/2026"), ("form.cat", "Transfer: Acme Checking")]);
    assert_eq!(
        s.ui.form.as_ref().unwrap().err,
        "There is no other account called “Acme Checking”. Choose one from the list."
    );
    assert_eq!(r.invalid.as_deref(), Some("form.cat"));
    assert_eq!(s.book.reminders.iter().find(|r| r.id == rid).unwrap().next, "2026-12-06", "not paid");
}

#[test]
fn edit_series_refuses_a_bad_next_date_or_an_unknown_account() {
    let mut s = sample();
    let before = s.book.reminders.iter().find(|r| r.payee == "AT&T").unwrap().clone();
    menu(&mut s, &format!("bill-edit:{}", before.id));
    assert!(matches!(&s.ui.form.as_ref().unwrap().kind, FormKind::Bill(BillForm::Reminder { is_new: false, .. })));
    with(&mut s, Intent::FormSubmit, &[("form.next", "soon")]);
    assert_eq!(s.ui.form.as_ref().unwrap().err, "Type the next due date as month/day/year, for example 1/15/2027.");
    with(&mut s, Intent::FormSubmit, &[("form.next", "1/10/2027"), ("form.cat", "Transfer: Swiss Bank")]);
    assert_eq!(
        s.ui.form.as_ref().unwrap().err,
        "There is no other account called “Swiss Bank”. Choose one from the list."
    );
    assert_eq!(s.book.reminders.iter().find(|r| r.id == before.id).unwrap().cat, before.cat);
}

#[test]
fn bills_due_the_same_day_list_in_the_order_they_were_made() {
    let mut s = crate::testkit::sample();
    let proto = s.book.reminders[0].clone();
    s.book.reminders.clear();
    for id in [30, 10, 20] {
        s.book.reminders.push(Reminder { id, next: "2026-12-20".into(), ..proto.clone() });
    }
    s.book.reminders.push(Reminder { id: 40, next: "2026-12-01".into(), ..proto });
    assert_eq!(sorted(&s).iter().map(|r| r.id).collect::<Vec<_>>(), [40, 10, 20, 30]);
}
