//! Money and dates: parsing what the user types and the words shown back. Dates are ISO `YYYY-MM-DD` strings
//! throughout, as in the book file; amounts are `i64` cents.

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// 1234567 -> "12,345.67"; negative with a leading "−" when `sign`.
pub fn money(c: i64, sign: bool) -> String {
    let a = c.unsigned_abs();
    let whole = (a / 100).to_string();
    let mut grouped = String::new();
    for (i, ch) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    let s = format!("{grouped}.{:02}", a % 100);
    if c < 0 && sign {
        format!("−{s}")
    } else {
        s
    }
}

pub fn m(c: i64) -> String {
    money(c, true)
}

/// "$1,234.56" or "−$1,234.56".
pub fn signed_money(c: i64) -> String {
    if c < 0 {
        format!("−${}", money(c, false))
    } else {
        format!("${}", money(c, true))
    }
}

/// The largest amount, in cents, that can be typed or imported: $99,999,999,999.99.
pub const MAX_CENTS: i64 = 9_999_999_999_999;

/// Adds amounts in cents without overflowing: past ±i64::MAX the total stays there (never i64::MIN, so it can always
/// be negated).
pub fn total(xs: impl IntoIterator<Item = i64>) -> i64 {
    xs.into_iter().map(i128::from).sum::<i128>().clamp(-(i64::MAX as i128), i64::MAX as i128) as i64
}

/// Typed amount -> cents. Empty is 0; None when it isn't a number with at most two decimals, or is over MAX_CENTS.
pub fn parse_amount(s: &str) -> Option<i64> {
    let s: String = s.chars().filter(|c| !matches!(c, '$' | ',') && !c.is_whitespace()).collect();
    let s = s.replacen('−', "-", 1);
    if s.is_empty() {
        return Some(0);
    }
    let (neg, body) = match s.strip_prefix('-') {
        Some(b) => (true, b),
        None => (false, s.as_str()),
    };
    let (whole, frac) = match body.split_once('.') {
        Some((w, f)) => (w, f),
        None => (body, ""),
    };
    let digits = |x: &str| x.chars().all(|c| c.is_ascii_digit());
    if !digits(whole) || !digits(frac) || frac.len() > 2 || (whole.is_empty() && frac.is_empty()) {
        return None;
    }
    if whole.is_empty() && !body.starts_with('.') {
        return None;
    }
    let w: i64 = if whole.is_empty() { 0 } else { whole.parse().ok()? };
    let f: i64 = format!("{frac:0<2}").parse().ok()?;
    let c = w.checked_mul(100)?.checked_add(f)?;
    (c <= MAX_CENTS).then_some(if neg { -c } else { c })
}

pub fn ymd(iso: &str) -> (i32, u32, u32) {
    let mut p = iso.split('-').map(|x| x.parse::<i64>().unwrap_or(0));
    (p.next().unwrap_or(0) as i32, p.next().unwrap_or(1) as u32, p.next().unwrap_or(1) as u32)
}

/// A real date written as "YYYY-MM-DD".
pub fn is_iso(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10 && b[4] == b'-' && b[7] == b'-' && s.is_ascii()
        && s.split('-').all(|p| !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit()))
        && { let (y, m, d) = ymd(s); valid(y, m, d).as_deref() == Some(s) }
}

pub fn iso(y: i32, m: u32, d: u32) -> String {
    format!("{y:04}-{m:02}-{d:02}")
}

// Days since 1970-01-01 (Howard Hinnant's civil-date algorithms).
fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y } as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = m as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    ((if m <= 2 { y + 1 } else { y }) as i32, m, d)
}

/// The date `n` days after (or before) `iso`.
pub fn add_days(date: &str, n: i64) -> String {
    let (y, m, d) = ymd(date);
    let (y, m, d) = civil_from_days(days_from_civil(y, m, d) + n);
    iso(y, m, d)
}

/// Days since 1970-01-01, to count the days between two dates.
pub fn day_number(date: &str) -> i64 {
    let (y, m, d) = ymd(date);
    days_from_civil(y, m, d)
}

/// Like JavaScript's Date.UTC: months and days out of range roll over (day 0 is the previous month's last day).
pub fn norm(y: i32, m: i32, d: i32) -> String {
    let y = y + (m - 1).div_euclid(12);
    let m = ((m - 1).rem_euclid(12) + 1) as u32;
    let (y, m, d) = civil_from_days(days_from_civil(y, m, 1) + d as i64 - 1);
    iso(y, m, d)
}

/// 0 = Sunday.
pub fn weekday(date: &str) -> i64 {
    let (y, m, d) = ymd(date);
    (days_from_civil(y, m, d) + 4).rem_euclid(7)
}

pub fn valid(y: i32, m: u32, d: u32) -> Option<String> {
    let s = iso(y, m, d);
    (m >= 1 && m <= 12 && d >= 1 && add_days(&s, 0) == s).then_some(s)
}

/// "12/10/2026", "12-10-26", "12/10" (this year) or "2026-12-10" -> ISO. None if it isn't a real date.
pub fn parse_date(s: &str, today: &str) -> Option<String> {
    let s = s.trim();
    let nums: Vec<&str> = s.split(['/', '.', '-']).collect();
    let all_digits = nums.iter().all(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
    if !all_digits {
        return None;
    }
    if nums.len() == 3 && nums[0].len() == 4 && s.contains('-') && !s.contains('/') {
        return valid(nums[0].parse().ok()?, nums[1].parse().ok()?, nums[2].parse().ok()?);
    }
    if !(2..=3).contains(&nums.len()) || nums[0].len() > 2 || nums[1].len() > 2 {
        return None;
    }
    let mut y: i32 = match nums.get(2) {
        Some(n) if n.len() == 2 || n.len() == 4 => n.parse().ok()?,
        Some(_) => return None,
        None => ymd(today).0,
    };
    if y < 100 {
        y += 2000;
    }
    valid(y, nums[0].parse().ok()?, nums[1].parse().ok()?)
}

/// Quicken 2017's date keys (help page "Keyboard Shortcuts"). Pressing a period key again moves a whole period:
/// m on the 1st goes to the previous month's 1st, h on the last day to next month's.
pub fn date_key(k: &str, date: &str, today: &str) -> Option<String> {
    let (y, m, d) = ymd(date);
    let (yi, mi, di) = (y, m as i32, d as i32);
    let dow = weekday(date);
    Some(match k.to_lowercase().as_str() {
        "t" => today.to_string(),
        "+" | "=" => add_days(date, 1),
        "-" | "−" => add_days(date, -1),
        "." | ">" => add_days(date, 7),
        "," | "<" => add_days(date, -7),
        "w" => add_days(date, if dow == 0 { -7 } else { -dow }),
        "k" => add_days(date, if dow == 6 { 7 } else { 6 - dow }),
        "m" => {
            if di == 1 {
                norm(yi, mi - 1, 1)
            } else {
                norm(yi, mi, 1)
            }
        }
        "h" => {
            let last = norm(yi, mi + 1, 0);
            if date == last {
                norm(yi, mi + 2, 0)
            } else {
                last
            }
        }
        "y" => {
            if m == 1 && d == 1 {
                norm(yi - 1, 1, 1)
            } else {
                norm(yi, 1, 1)
            }
        }
        "r" => {
            if m == 12 && d == 31 {
                norm(yi + 1, 12, 31)
            } else {
                norm(yi, 12, 31)
            }
        }
        _ => return None,
    })
}

/// "Dec 10" this year, "12/10/2025" another year (register dates).
pub fn fmt_date(date: &str, today: &str) -> String {
    let (y, m, d) = ymd(date);
    if y == ymd(today).0 {
        format!("{} {d}", MONTHS[m as usize - 1])
    } else {
        format!("{m}/{d}/{y}")
    }
}

/// "Dec 10" this year, "Dec 10, 2025" another year (sentences).
pub fn day_name(date: &str, today: &str) -> String {
    let (y, m, d) = ymd(date);
    if y == ymd(today).0 {
        format!("{} {d}", MONTHS[m as usize - 1])
    } else {
        format!("{} {d}, {y}", MONTHS[m as usize - 1])
    }
}

/// "12/10/2026", the form date fields show.
pub fn mdy(date: &str) -> String {
    let (y, m, d) = ymd(date);
    format!("{m}/{d}/{y}")
}

pub fn month_name(m: u32) -> &'static str {
    MONTHS[m as usize - 1]
}

/// HTML-escapes text for element content and quoted attributes.
pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#39;"),
            _ => o.push(c),
        }
    }
    o
}

#[cfg(test)]
mod tests {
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
        for bad in ["", "20", "2026-12-1", "2026-12-100", "2025-02-29", "2026-13-01", "2026/12/10", "2026-1é-1", "+026-12-10",
            "２０２６-12-10"] {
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
            ("t", "2026-12-10"), (".", "2026-12-17"), (">", "2026-12-24"), (",", "2026-12-17"), ("<", "2026-12-10"),
            ("w", "2026-12-06"), ("w", "2026-11-29"), ("k", "2026-12-05"), ("k", "2026-12-12"),
            ("m", "2026-12-01"), ("m", "2026-11-01"), ("h", "2026-11-30"), ("h", "2026-12-31"),
            ("y", "2026-01-01"), ("y", "2025-01-01"), ("r", "2025-12-31"), ("r", "2026-12-31"),
            ("t", "2026-12-10"), ("+", "2026-12-11"), ("-", "2026-12-10"),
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
}
