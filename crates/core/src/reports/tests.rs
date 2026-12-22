use crate::controller::{Intent, View};
use crate::testkit::{go, sample};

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
    assert!(
        !is_income("Uncategorized", -100, &inc)
            && !is_income("Incomes", 5000, &inc)
            && !is_income("Groceries", 5000, &inc)
    );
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
    let text = crate::testkit::text(&super::sheet(&s, ""));
    assert!(text.contains("Net worth") && !text.contains("NaN"), "{text}");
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

fn ln<'a>(a: &'a crate::model::Account, cat: &str, amt: i64) -> super::Ln<'a> {
    super::Ln { t: &a.txns[0], a, cat: cat.into(), amt, inc: false }
}

#[test]
fn a_category_that_nets_to_zero_is_left_out_of_a_summary() {
    let s = sample();
    let a = s.book.acct("chk").unwrap();
    let ls = [ln(a, "Gifts", -500), ln(a, "Gifts", 500), ln(a, "Food", -300), ln(a, "Zero", 0)];
    let v = super::sum_by(ls.iter(), |l| l.cat.clone());
    assert_eq!(v, [("Food".to_string(), 300)]);
    let ls = [ln(a, "A", -300), ln(a, "B", -900), ln(a, "C", -300)];
    let v: Vec<String> = super::sum_by(ls.iter(), |l| l.cat.clone()).into_iter().map(|x| x.0).collect();
    assert_eq!(v, ["B", "A", "C"], "largest first, first seen among equals");
}

#[test]
fn the_last_12_months_end_the_day_before_this_month_starts() {
    let r = super::Rep { range: "last12".into(), ..Default::default() };
    assert_eq!(super::range(&r, "2026-12-10"), ("2025-12-01".to_string(), "2026-11-30".to_string()));
    assert_eq!(super::range(&r, "2026-01-31"), ("2025-01-01".to_string(), "2025-12-31".to_string()));
}

#[test]
fn money_in_with_no_category_is_income_only_when_it_is_more_than_nothing() {
    use super::is_income;
    assert!(
        is_income("No category", 1, &[]) && !is_income("No category", 0, &[]) && !is_income("Uncategorized", 0, &[])
    );
}

#[test]
fn net_worth_counts_what_is_dated_the_day_itself() {
    let mut s = sample();
    let range = ("2026-12-01".to_string(), "2026-12-10".to_string());
    let before = super::worth(&s, &range).head;
    let t = s.book.accounts[0].txns[0].clone();
    s.book.accounts[0].txns.push(crate::model::Txn {
        id: 99_999,
        date: "2026-12-10".into(),
        amt: 1_234_500,
        link: None,
        ..t
    });
    assert_ne!(super::worth(&s, &range).head, before);
}
