use super::*;
const T: &str = "2026-12-10";

#[test]
fn money_formats() {
    assert_eq!(money(123456789, true), "1,234,567.89");
    assert_eq!(money(-5, true), "−0.05");
    assert_eq!(money(-5, false), "0.05");
    assert_eq!(signed_money(-110265), "−$1,102.65");
}

#[test]
fn iso_dates_are_real_days() {
    for ok in ["2026-12-10", "2024-02-29", "0001-01-01"] {
        assert!(is_iso(ok), "{ok}");
    }
    for bad in [
        "",
        "20",
        "2026-12-1",
        "2026-12-100",
        "2025-02-29",
        "2026-13-01",
        "2026/12/10",
        "2026-1é-1",
        "+026-12-10",
        "２０２６-12-10",
    ] {
        assert!(!is_iso(bad), "{bad}");
    }
}

#[test]
fn amounts_parse() {
    assert_eq!(parse_amount("68.40"), Some(6840));
    assert_eq!(parse_amount("$1,234.5"), Some(123450));
    assert_eq!(parse_amount(".5"), Some(50));
    assert_eq!(parse_amount("−25"), Some(-2500));
    assert_eq!(parse_amount(""), Some(0));
    assert_eq!(parse_amount("12.345"), None);
    assert_eq!(parse_amount("99,999,999,999.99"), Some(MAX_CENTS));
    assert_eq!(parse_amount("-99999999999.99"), Some(-MAX_CENTS));
    assert_eq!(parse_amount("100,000,000,000"), None);
    assert_eq!(parse_amount("92233720368547758.07"), None);
    assert_eq!(parse_amount("99999999999999999999999"), None);
    assert_eq!(parse_amount("abc"), None);
    assert_eq!(parse_amount("5."), Some(500));
    assert_eq!(parse_amount("1 000"), Some(100000));
    assert_eq!(parse_amount("1,234.56"), Some(123456));
    for bad in ["12,50", "1,2345", "1,23,456", ",500", "1,000,00", "5.1,000", "1234,567"] {
        assert_eq!(parse_amount(bad), None, "{bad}");
    }
}

#[test]
fn zero_never_shows_a_minus() {
    assert_eq!(money(0, true), "0.00");
    assert_eq!(m(-1), "−0.01");
}

#[test]
fn a_two_digit_year_is_the_nearest_to_today() {
    assert_eq!(parse_date("1/5/99", T).as_deref(), Some("1999-01-05"));
    assert_eq!(parse_date("1/5/30", T).as_deref(), Some("2030-01-05"));
    assert_eq!(parse_date("1/5/26", T).as_deref(), Some("2026-01-05"));
    assert_eq!(parse_date("1/5/1999", T).as_deref(), Some("1999-01-05"));
    assert_eq!(parse_date("1/5/99", "2090-01-01").as_deref(), Some("2099-01-05"));
}

#[test]
fn dates_parse() {
    assert_eq!(parse_date("12/10/2026", T).as_deref(), Some("2026-12-10"));
    assert_eq!(parse_date("2/29/2024", T).as_deref(), Some("2024-02-29"));
    assert_eq!(parse_date("2/29/2026", T), None);
    assert_eq!(parse_date("13/45/2026", T), None);
    assert_eq!(parse_date("1/5", T).as_deref(), Some("2026-01-05"));
    assert_eq!(parse_date("1-5-25", T).as_deref(), Some("2025-01-05"));
    assert_eq!(parse_date("2026-1-5", T).as_deref(), Some("2026-01-05"));
}

// The same sequence as ui/checks/quicken-keys-walkthrough.js.
#[test]
fn quicken_date_keys() {
    let seq = [
        ("t", "2026-12-10"),
        (".", "2026-12-17"),
        (">", "2026-12-24"),
        (",", "2026-12-17"),
        ("<", "2026-12-10"),
        ("w", "2026-12-06"),
        ("w", "2026-11-29"),
        ("k", "2026-12-05"),
        ("k", "2026-12-12"),
        ("m", "2026-12-01"),
        ("m", "2026-11-01"),
        ("h", "2026-11-30"),
        ("h", "2026-12-31"),
        ("y", "2026-01-01"),
        ("y", "2025-01-01"),
        ("r", "2025-12-31"),
        ("r", "2026-12-31"),
        ("t", "2026-12-10"),
        ("+", "2026-12-11"),
        ("-", "2026-12-10"),
    ];
    let mut d = T.to_string();
    for (k, want) in seq {
        d = date_key(k, &d, T).unwrap();
        assert_eq!(d, want, "key {k}");
    }
}

#[test]
fn display_dates() {
    assert_eq!(fmt_date("2026-01-05", T), "Jan 5");
    assert_eq!(fmt_date("2025-01-05", T), "1/5/2025");
    assert_eq!(day_name("2025-01-05", T), "Jan 5, 2025");
    assert_eq!(weekday("2026-12-10"), 4);
}
