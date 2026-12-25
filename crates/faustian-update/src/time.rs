//! The two time shapes the feed uses, without a date library: `YYYY-MM-DDTHH:MM:SSZ` (UTC only)
//! and the date `YYYY-MM-DD` (a key's `notAfter`, valid to the end of that UTC day).

use std::time::{SystemTime, UNIX_EPOCH};

/// Seconds since 1970-01-01T00:00:00Z.
pub type Unix = i64;

/// The clock-skew rule (plan/13 decision 39). Clients compare signed times with their clock
/// allowing this much error, and no more:
///
/// - a signed `generated` (feed or `keys.json`) later than `clock + CLOCK_SKEW` is refused
///   (`bad-feed`, "check the system clock") and never becomes a replay floor;
/// - a feed is expired once `now > expires + CLOCK_SKEW`, where `now` is the later of the
///   clock and the verified `keys.json` `generated`;
/// - a `keys.json` is expired once `clock > expires + CLOCK_SKEW`.
///
/// A clock more than a day slow therefore sees no updates until it is fixed (the error says
/// so); a release key holder can push a client's floor at most a day ahead of real time.
pub const CLOCK_SKEW: Unix = 24 * 3600;

/// How long a signed `keys.json` stays valid (plan/13 decision 39, extended by the coordinator
/// in review round 2): `expires - generated` is at most this. The root re-signs it at the
/// yearly release-key rotation, so 400 days is a year with a margin. A client refuses a key
/// list once `clock > expires + CLOCK_SKEW` (`expired`), so a `keys.json` from before a
/// revocation stops working on its own, even on an install that never saw the newer one.
pub const KEYS_VALIDITY: Unix = 400 * 86_400;

/// How long a signed feed stays valid (plan/13 decision 39): `expires - generated` is at most
/// this. CI re-signs every feed well inside it (`cargo xtask feed resign`).
pub const FEED_VALIDITY: Unix = 30 * 86_400;

pub fn now() -> Unix {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    // Howard Hinnant's algorithm.
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (
        if m <= 2 {
            yoe + era * 400 + 1
        } else {
            yoe + era * 400
        },
        m,
        d,
    )
}

fn num(s: &str) -> Option<i64> {
    (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        .then(|| s.parse().ok())
        .flatten()
}

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// `YYYY-MM-DD` → the start of that UTC day.
pub fn parse_date(s: &str) -> Option<Unix> {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let (y, m, d) = (num(&s[0..4])?, num(&s[5..7])?, num(&s[8..10])?);
    if !(1..=12).contains(&m) || d < 1 || d > days_in_month(y, m) {
        return None;
    }
    Some(days_from_civil(y, m, d) * 86_400)
}

/// `YYYY-MM-DDTHH:MM:SSZ` → Unix seconds.
pub fn parse_rfc3339(s: &str) -> Option<Unix> {
    let b = s.as_bytes();
    if b.len() != 20 || b[10] != b'T' || b[13] != b':' || b[16] != b':' || b[19] != b'Z' {
        return None;
    }
    let day = parse_date(&s[0..10])?;
    let (h, mi, se) = (num(&s[11..13])?, num(&s[14..16])?, num(&s[17..19])?);
    if h > 23 || mi > 59 || se > 59 {
        return None;
    }
    Some(day + h * 3600 + mi * 60 + se)
}

pub fn format_rfc3339(t: Unix) -> String {
    let (y, m, d) = civil_from_days(t.div_euclid(86_400));
    let s = t.rem_euclid(86_400);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        s / 3600,
        s / 60 % 60,
        s % 60
    )
}

/// The last second a `notAfter` date allows (the end of that UTC day).
pub fn end_of_date(s: &str) -> Option<Unix> {
    parse_date(s).map(|d| d + 86_399)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        for s in [
            "1970-01-01T00:00:00Z",
            "2026-12-24T23:59:59Z",
            "2028-02-29T12:00:00Z",
            "2100-03-01T00:00:01Z",
        ] {
            assert_eq!(format_rfc3339(parse_rfc3339(s).unwrap()), s);
        }
        assert_eq!(parse_rfc3339("2026-12-24T00:00:00Z"), Some(1_798_070_400));
    }

    #[test]
    fn refuses_other_shapes() {
        for s in [
            "2026-12-24T00:00:00+01:00",
            "2026-12-24 00:00:00Z",
            "2026-02-30T00:00:00Z",
            "2027-02-29T00:00:00Z",
            "2026-13-01T00:00:00Z",
            "2026-12-24T24:00:00Z",
            "+026-12-24T00:00:00Z",
        ] {
            assert_eq!(parse_rfc3339(s), None, "{s}");
        }
        assert_eq!(parse_date("2026-1-01"), None);
    }

    #[test]
    fn not_after_covers_the_whole_day() {
        let end = end_of_date("2028-06-30").unwrap();
        assert_eq!(format_rfc3339(end), "2028-06-30T23:59:59Z");
    }
}
