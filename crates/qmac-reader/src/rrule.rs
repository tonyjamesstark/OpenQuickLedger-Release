//! iCalendar RRULEs (`ZSCHEDULEENTRY.ZPATTERN`) -> the app's repeats. Only the rules the app can follow are read;
//! anything else is reported.

/// "FREQ=MONTHLY;INTERVAL=3;BYMONTHDAY=1" -> "quarterly".
pub fn repeat(rule: &str) -> Option<String> {
    let rule = rule.trim().trim_start_matches("RRULE:");
    let mut freq = "";
    let mut interval = 1;
    for part in rule.split(';') {
        let (k, v) = part.split_once('=')?;
        match k.trim().to_ascii_uppercase().as_str() {
            "FREQ" => freq = v.trim(),
            "INTERVAL" => interval = v.trim().parse().ok()?,
            // A count or end date limits how long it runs, not how often.
            "BYMONTHDAY" | "BYDAY" | "WKST" | "COUNT" | "UNTIL" | "BYMONTH" => {}
            _ => return None,
        }
    }
    Some(match (freq.to_ascii_uppercase().as_str(), interval) {
        ("WEEKLY", 1) => "weekly",
        ("WEEKLY", 2) => "biweekly",
        ("MONTHLY", 1) => "monthly",
        ("MONTHLY", 3) => "quarterly",
        ("MONTHLY", 6) => "semiannual",
        ("MONTHLY", 12) | ("YEARLY", 1) => "yearly",
        _ => return None,
    }.into())
}

#[cfg(test)]
mod tests {
    use super::repeat;

    #[test]
    fn rules_the_app_can_follow() {
        assert_eq!(repeat("FREQ=MONTHLY;INTERVAL=1;BYMONTHDAY=6").as_deref(), Some("monthly"));
        assert_eq!(repeat("RRULE:FREQ=WEEKLY;INTERVAL=2;BYDAY=FR").as_deref(), Some("biweekly"));
        assert_eq!(repeat("FREQ=MONTHLY;INTERVAL=3").as_deref(), Some("quarterly"));
        assert_eq!(repeat("FREQ=YEARLY;COUNT=5").as_deref(), Some("yearly"));
        assert_eq!(repeat("FREQ=DAILY;INTERVAL=1"), None);
        assert_eq!(repeat("FREQ=MONTHLY;BYSETPOS=-1;BYDAY=MO"), None);
        assert_eq!(repeat(""), None);
    }

    #[test]
    fn twice_a_year_and_every_twelve_months_are_named_plainly() {
        assert_eq!(repeat("FREQ=MONTHLY;INTERVAL=6").as_deref(), Some("semiannual"));
        assert_eq!(repeat("FREQ=MONTHLY;INTERVAL=12").as_deref(), Some("yearly"));
        assert_eq!(repeat("FREQ=MONTHLY;INTERVAL=4"), None);
    }
}
