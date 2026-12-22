use super::{read, repeat, Rule};

#[test]
fn rules_the_app_can_follow() {
    assert_eq!(repeat("FREQ=MONTHLY;INTERVAL=1;BYMONTHDAY=6").as_deref(), Some("monthly"));
    assert_eq!(repeat("RRULE:FREQ=WEEKLY;INTERVAL=2;BYDAY=FR").as_deref(), Some("biweekly"));
    assert_eq!(repeat("FREQ=MONTHLY;INTERVAL=3").as_deref(), Some("quarterly"));
    assert_eq!(repeat("FREQ=YEARLY;COUNT=5").as_deref(), Some("yearly"));
    assert_eq!(repeat("FREQ=DAILY;INTERVAL=1"), None);
    assert_eq!(repeat("FREQ=MONTHLY;X-FOO=1"), None);
    assert_eq!(repeat(""), None);
    assert!(!read("FREQ=MONTHLY;INTERVAL=1;BYMONTHDAY=6").rough);
    assert!(!read("FREQ=WEEKLY;BYDAY=FR").rough);
}

#[test]
fn twice_a_year_and_every_twelve_months_are_named_plainly() {
    assert_eq!(repeat("FREQ=MONTHLY;INTERVAL=6").as_deref(), Some("semiannual"));
    assert_eq!(repeat("FREQ=MONTHLY;INTERVAL=12").as_deref(), Some("yearly"));
    assert_eq!(repeat("FREQ=MONTHLY;INTERVAL=4"), None);
}

#[test]
fn an_nth_weekday_the_last_day_or_several_days_are_only_roughly_followed() {
    for r in [
        "FREQ=MONTHLY;BYDAY=2TU",
        "FREQ=MONTHLY;BYDAY=-1FR",
        "FREQ=MONTHLY;BYMONTHDAY=-1",
        "FREQ=MONTHLY;BYMONTHDAY=1,15",
        "FREQ=WEEKLY;BYDAY=MO,TH",
        "FREQ=MONTHLY;BYSETPOS=-1;BYDAY=MO",
    ] {
        let got = read(r);
        assert!(got.rough, "{r}");
        assert!(got.repeat.is_some(), "{r}");
    }
}

#[test]
fn an_end_date_or_a_count_is_kept_for_the_import_to_report() {
    assert_eq!(
        read("FREQ=MONTHLY;UNTIL=20270315T000000Z"),
        Rule {
            repeat: Some("monthly".into()),
            rough: false,
            until: Some("2027-03-15".into()),
            counted: false,
            day: None
        }
    );
    assert_eq!(read("FREQ=MONTHLY;BYMONTHDAY=31").day, Some(31));
    assert_eq!(read("FREQ=MONTHLY;BYMONTHDAY=-1").day, None);
    assert!(read("FREQ=WEEKLY;COUNT=10").counted);
    assert_eq!(read("FREQ=MONTHLY;UNTIL=soon"), Rule::default());
}
