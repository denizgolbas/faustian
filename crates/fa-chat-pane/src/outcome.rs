//! Where a chat's work stands in words (v2's `chatoutcome.js`), from faustiand's `outcome` and
//! `resetsAt`.

use jiff::{Timestamp, tz::TimeZone};

/// The words for where a chat's work stands, when it is not simply working or waiting: the shell
/// list's line under its tag and the chat page's last line (v2's `OUTCOME_TAG` and its `tail
/// outcome`), in v2's words (`chatoutcome.js` `words`): "Yarım kaldı"; "Limit doldu · 07:00'de
/// açılır" when the hub says when the limit opens (`resetsAt`, ms), "Limit doldu" when it does
/// not. Empty for the others: v2 draws their line from the state.
pub fn words(outcome: &str, resets_at: Option<i64>, now: Timestamp, tz: &TimeZone) -> String {
    match outcome {
        "interrupted" => "Yarım kaldı".into(),
        "limit" => match resets_at.and_then(|ms| Timestamp::from_millisecond(ms).ok()) {
            Some(at) => format!("Limit doldu · {}'de açılır", opens_at(at, now, tz)),
            None => "Limit doldu".into(),
        },
        _ => String::new(),
    }
}

/// When the limit opens, as v2 says it (`chatoutcome.js` `opensAt`): "07:00" today (or in the
/// past), "yarın 07:00", else "2 Oca 07:00".
fn opens_at(at: Timestamp, now: Timestamp, tz: &TimeZone) -> String {
    const MONTHS: [&str; 12] = [
        "Oca", "Şub", "Mar", "Nis", "May", "Haz", "Tem", "Ağu", "Eyl", "Eki", "Kas", "Ara",
    ];
    let (at, now) = (at.to_zoned(tz.clone()), now.to_zoned(tz.clone()));
    let hm = format!("{:02}:{:02}", at.hour(), at.minute());
    let days = now
        .date()
        .until(at.date())
        .map(|span| span.get_days())
        .unwrap_or(0);
    match days {
        ..=0 => hm,
        1 => format!("yarın {hm}"),
        _ => format!("{} {} {hm}", at.day(), MONTHS[(at.month() - 1) as usize]),
    }
}
