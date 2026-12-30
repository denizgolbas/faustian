//! Where a chat's work stands in words (v2's `chatoutcome.js`), from faustiand's `outcome` and
//! `resetsAt`.

use std::sync::atomic::{AtomicBool, Ordering};

use jiff::{Timestamp, tz::TimeZone};

/// The language of the words: v2's two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Tr,
    En,
}

static ENGLISH: AtomicBool = AtomicBool::new(false);

/// The language [`words`] speaks from now on: the app gives the user's once, when it starts.
/// Turkish until then (v2's shell page, which has no other).
pub fn set_language(lang: Lang) {
    ENGLISH.store(lang == Lang::En, Ordering::Relaxed);
}

/// The language [`words`] speaks.
pub fn language() -> Lang {
    if ENGLISH.load(Ordering::Relaxed) {
        Lang::En
    } else {
        Lang::Tr
    }
}

/// The words for where a chat's work stands, when it is not simply working or waiting: the shell
/// list's line under its tag and the chat page's last line (v2's `OUTCOME_TAG` and its `tail
/// outcome`), in v2's words (`chatoutcome.js` `words`): "Yarım kaldı"; "Hata" (v2's list and
/// tag say it from the chat's failed state); "Limit doldu · 07:00'de
/// açılır" when the hub says when the limit opens (`resetsAt`, ms), "Limit doldu" when it does
/// not. Empty for the others: v2 draws their line from the state. In the user's language
/// ([`set_language`]).
pub fn words(outcome: &str, resets_at: Option<i64>, now: Timestamp, tz: &TimeZone) -> String {
    words_in(language(), outcome, resets_at, now, tz)
}

/// [`words`] in `lang`. English: "Interrupted", "Error", "Limit reached · opens 07:00", "Limit
/// reached".
pub fn words_in(
    lang: Lang,
    outcome: &str,
    resets_at: Option<i64>,
    now: Timestamp,
    tz: &TimeZone,
) -> String {
    let opens = resets_at.and_then(|ms| Timestamp::from_millisecond(ms).ok());
    match (outcome, lang, opens) {
        ("interrupted", Lang::Tr, _) => "Yarım kaldı".into(),
        ("interrupted", Lang::En, _) => "Interrupted".into(),
        ("error", Lang::Tr, _) => "Hata".into(),
        ("error", Lang::En, _) => "Error".into(),
        ("limit", Lang::Tr, Some(at)) => {
            format!("Limit doldu · {}'de açılır", opens_at(lang, at, now, tz))
        }
        ("limit", Lang::En, Some(at)) => {
            format!("Limit reached · opens {}", opens_at(lang, at, now, tz))
        }
        ("limit", Lang::Tr, None) => "Limit doldu".into(),
        ("limit", Lang::En, None) => "Limit reached".into(),
        _ => String::new(),
    }
}

/// When the limit opens, as v2 says it (`chatoutcome.js` `opensAt`): "07:00" today (or in the
/// past), "yarın 07:00", else "2 Oca 07:00"; in English "07:00", "tomorrow 07:00", "2 Jan 07:00".
pub(crate) fn opens_at(lang: Lang, at: Timestamp, now: Timestamp, tz: &TimeZone) -> String {
    const TR: [&str; 12] = [
        "Oca", "Şub", "Mar", "Nis", "May", "Haz", "Tem", "Ağu", "Eyl", "Eki", "Kas", "Ara",
    ];
    const EN: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let (months, tomorrow) = match lang {
        Lang::Tr => (TR, "yarın"),
        Lang::En => (EN, "tomorrow"),
    };
    let (at, now) = (at.to_zoned(tz.clone()), now.to_zoned(tz.clone()));
    let hm = format!("{:02}:{:02}", at.hour(), at.minute());
    let days = now
        .date()
        .until(at.date())
        .map(|span| span.get_days())
        .unwrap_or(0);
    match days {
        ..=0 => hm,
        1 => format!("{tomorrow} {hm}"),
        _ => format!("{} {} {hm}", at.day(), months[(at.month() - 1) as usize]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words in each language, whatever the process speaks.
    #[test]
    fn the_words_are_in_both_languages() {
        let tz = TimeZone::UTC;
        let now: Timestamp = "2027-01-01T12:00:00Z".parse().unwrap();
        let at = |text: &str| Some(text.parse::<Timestamp>().unwrap().as_millisecond());
        let say = |lang, outcome: &str, at| words_in(lang, outcome, at, now, &tz);
        assert_eq!(say(Lang::Tr, "interrupted", None), "Yarım kaldı");
        assert_eq!(say(Lang::En, "interrupted", None), "Interrupted");
        assert_eq!(say(Lang::Tr, "error", None), "Hata");
        assert_eq!(say(Lang::En, "error", None), "Error");
        assert_eq!(say(Lang::Tr, "limit", None), "Limit doldu");
        assert_eq!(say(Lang::En, "limit", None), "Limit reached");
        let today = at("2027-01-01T19:00:00Z");
        assert_eq!(
            say(Lang::Tr, "limit", today),
            "Limit doldu · 19:00'de açılır"
        );
        assert_eq!(say(Lang::En, "limit", today), "Limit reached · opens 19:00");
        let tomorrow = at("2027-01-02T07:05:00Z");
        assert_eq!(
            say(Lang::En, "limit", tomorrow),
            "Limit reached · opens tomorrow 07:05"
        );
        let later = at("2027-02-03T10:00:00Z");
        assert_eq!(
            say(Lang::Tr, "limit", later),
            "Limit doldu · 3 Şub 10:00'de açılır"
        );
        assert_eq!(
            say(Lang::En, "limit", later),
            "Limit reached · opens 3 Feb 10:00"
        );
        assert_eq!(say(Lang::En, "done", None), "");
    }
}
