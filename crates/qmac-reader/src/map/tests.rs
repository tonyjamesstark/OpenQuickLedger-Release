use super::*;

#[test]
fn dates_read_as_quicken_stores_them() {
    assert_eq!(date(818_942_400.0), "2026-12-14", "12:00 UTC, as Quicken 2017 wrote 12/14/26");
    assert_eq!(date(0.0), "2001-01-01");
    assert_eq!(date(818_553_600.0), "2026-12-10");
    assert_eq!(date(818_553_600.0 + 10.0 * 3600.0), "2026-12-10", "Hawaii midnight");
    assert_eq!(date(818_553_600.0 - 10.0 * 3600.0), "2026-12-10", "Sydney midnight");
    assert_eq!(date(818_553_600.0 - 11.0 * 3600.0), "2026-12-10", "Sydney midnight in summer (UTC+11)");
    assert_eq!(date(818_553_600.0 - 11.0 * 3600.0 - 1.0), "2026-12-09");
    assert_eq!(date(818_553_600.0 + 13.0 * 3600.0 - 1.0), "2026-12-10", "the last second read as that day");
    assert_eq!(date(818_553_600.0 + 5.0 * 3600.0), "2026-12-10", "US Eastern midnight");
    assert_eq!(date(818_553_600.0 - 3600.0), "2026-12-10", "Central European midnight");
    assert_eq!(date(-86_400.0), "2000-12-31");
}

#[test]
#[allow(clippy::excessive_precision)] // the stored binary value, written out as Core Data holds it
fn decimals_become_exact_cents() {
    let c = |v: V| cents(&v);
    assert_eq!(c(V::Real(-68.4)), Some((-6840, false)));
    assert_eq!(c(V::Real(0.1 + 0.2)), Some((30, false)));
    assert_eq!(c(V::Real(0.28999999999999998)), Some((29, false)));
    assert_eq!(c(V::Text("1612.88".into())), Some((161_288, false)));
    assert_eq!(c(V::Text("-0.005".into())), Some((-1, true)));
    assert_eq!(c(V::Text("12.341".into())), Some((1234, true)));
    assert_eq!(c(V::Int(25)), Some((2500, false)));
    assert_eq!(c(V::Int(i64::MAX)), None, "too large to count in cents");
    assert_eq!(c(V::Text("0.2899".into())), Some((29, true)), "two nines are a real part of a cent, not float noise");
    assert_eq!(c(V::Text("0.28999999".into())), Some((29, false)));
    assert_eq!(c(V::Text("abc".into())), None);
    assert_eq!(c(V::Null), None);
}

#[test]
fn an_account_type_is_found_down_its_parents_and_unknown_ones_are_other() {
    let k = |t: &[&str]| kind(&t.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert_eq!(k(&["BROKERAGE"]), Kind::Investment);
    assert_eq!(k(&["RETIREMENT ACCOUNT"]), Kind::Investment);
    assert_eq!(k(&["ROLLOVER IRA"]), Kind::Investment);
    assert_eq!(k(&["MY 401K"]), Kind::Investment);
    assert_eq!(k(&["SOMETHING NEW", "SAVINGS"]), Kind::Savings, "the parent type decides when the child is unknown");
    assert_eq!(k(&["SOMETHING NEW"]), Kind::Other);
    assert_eq!(k(&[]), Kind::Other);
}

#[test]
fn an_amount_stored_as_binary_has_no_cents() {
    assert_eq!(cents(&V::Blob(vec![1, 2])), None);
}
