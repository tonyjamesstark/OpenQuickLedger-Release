//! iCalendar RRULEs (`ZSCHEDULEENTRY.ZPATTERN`) -> the app's repeats. Only the rules the app can follow are read;
//! anything else is reported.

/// What the app can keep of a rule.
#[derive(Debug, Default, PartialEq)]
pub struct Rule {
    /// weekly, biweekly, monthly, quarterly, semiannual or yearly; None when it is none of those.
    pub repeat: Option<String>,
    /// Only the nearest repeat: the rule names an nth or last weekday, the last day, or several days.
    pub rough: bool,
    /// UNTIL, as YYYY-MM-DD.
    pub until: Option<String>,
    pub counted: bool,
    /// The one day of the month it falls on (BYMONTHDAY), when the rule names one.
    pub day: Option<u32>,
}

/// "FREQ=MONTHLY;INTERVAL=3;BYMONTHDAY=1" -> "quarterly".
pub fn repeat(rule: &str) -> Option<String> {
    read(rule).repeat
}

pub fn read(rule: &str) -> Rule {
    let mut r = Rule::default();
    let rule = rule.trim().trim_start_matches("RRULE:");
    let mut freq = String::new();
    let mut interval = 1;
    for part in rule.split(';') {
        let Some((k, v)) = part.split_once('=') else { return Rule::default() };
        let v = v.trim();
        match k.trim().to_ascii_uppercase().as_str() {
            "FREQ" => freq = v.to_ascii_uppercase(),
            "INTERVAL" => match v.parse() {
                Ok(n) => interval = n,
                Err(_) => return Rule::default(),
            },
            "BYMONTHDAY" => {
                r.rough |= v.contains(',') || v.starts_with('-');
                r.day = v.parse().ok().filter(|d| (1..=31).contains(d));
            }
            // "MO" alone keeps the weekday of the next date; "2TU", "-1FR" or "MO,TH" don't repeat that way.
            "BYDAY" => {
                r.rough |=
                    v.contains(',') || v.chars().next().is_some_and(|c| c == '-' || c == '+' || c.is_ascii_digit())
            }
            "BYMONTH" => r.rough |= v.contains(','),
            "BYSETPOS" => r.rough = true,
            "WKST" => {}
            "COUNT" => r.counted = true,
            "UNTIL" => {
                let d: String = v.chars().take(8).collect();
                if d.len() != 8 || !d.bytes().all(|b| b.is_ascii_digit()) {
                    return Rule::default();
                }
                r.until = Some(format!("{}-{}-{}", &d[..4], &d[4..6], &d[6..]));
            }
            _ => return Rule::default(),
        }
    }
    r.repeat = Some(
        match (freq.as_str(), interval) {
            ("WEEKLY", 1) => "weekly",
            ("WEEKLY", 2) => "biweekly",
            ("MONTHLY", 1) => "monthly",
            ("MONTHLY", 3) => "quarterly",
            ("MONTHLY", 6) => "semiannual",
            ("MONTHLY", 12) | ("YEARLY", 1) => "yearly",
            _ => return Rule::default(),
        }
        .into(),
    );
    r
}

#[cfg(test)]
mod tests;
