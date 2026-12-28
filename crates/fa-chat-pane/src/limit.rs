//! 0zx3k0's limit question: an agent would loosen a protective or security limit of the registry
//! (MCP `set_limit`), and the hub puts a question in its own chat. It is a permission item
//! (`kind: "permission"`) with `code: "set_limit"` and `args: {key, class, old, new, fromName}`
//! (`old` and `new` as the hub writes them, with their units); its `title` is the hub's English
//! warning line, kept only as a fallback. Here the page gets what it shows of it, as
//! [`crate::more`]'s card: what the agent wants (the card's head), its two answers ("İzin Ver",
//! "Reddet") and why a question closed with no answer ("Reddedildi" when the hub started again
//! too: the change is refused then). The words are [`crate::notice`]'s, their one source, in
//! both languages.

use crate::notice;
use crate::outcome::Lang;
use serde_json::Value;

/// The item's `code`.
pub const CODE: &str = "set_limit";

/// What the agent wants, for the card's head: "Uşak 1 koruyucu bir limiti değiştirmek istiyor:
/// team.sendRate, 30 messages/h → 60 messages/h. İzin verilsin mi?" None for args this page does
/// not know (the hub's `title` is said then).
pub fn ask(lang: Lang, args: &Value) -> Option<String> {
    notice::words_in(lang, CODE, args)
}

/// An answer's words by its kind.
pub fn answer(lang: Lang, kind: &str) -> Option<&'static str> {
    notice::reach_option_in(lang, CODE, kind)
}

/// Why a question closed with no one's answer, as its decision: [`crate::more::closed`]'s
/// words, for the hub refuses the change the same ways (no answer in time, its chat closed, the
/// hub started again).
pub fn closed(lang: Lang, state: &str, decided_by: &str) -> &'static str {
    crate::more::closed(lang, state, decided_by)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn args(class: &str) -> Value {
        json!({"key": "team.sendRate", "class": class, "old": "30 messages/h",
            "new": "60 messages/h", "fromName": "Uşak 1"})
    }

    #[test]
    fn what_an_agent_loosening_a_limit_wants_is_said_in_both_languages() {
        assert_eq!(
            ask(Lang::Tr, &args("protective")).as_deref(),
            Some(
                "Uşak 1 koruyucu bir limiti değiştirmek istiyor: team.sendRate, 30 messages/h → \
                 60 messages/h. İzin verilsin mi?"
            )
        );
        assert_eq!(
            ask(Lang::Tr, &args("security")).as_deref(),
            Some(
                "Uşak 1 bir güvenlik limitini değiştirmek istiyor: team.sendRate, 30 messages/h → \
                 60 messages/h. Bunu yalnız sen onaylayabilirsin. İzin verilsin mi?"
            )
        );
        assert_eq!(
            ask(Lang::En, &args("protective")).as_deref(),
            Some(
                "Uşak 1 wants to change a protective limit: team.sendRate from 30 messages/h to \
                 60 messages/h. Allow?"
            )
        );
        assert_eq!(
            ask(Lang::En, &args("security")).as_deref(),
            Some(
                "Uşak 1 wants to change a security limit: team.sendRate from 30 messages/h to \
                 60 messages/h. Only you can allow it. Allow?"
            )
        );
        // The limit's name, when the hub gives one, instead of its key.
        let mut named = args("protective");
        named["label"] = "Ekip mesaj hızı".into();
        assert_eq!(
            ask(Lang::Tr, &named).as_deref(),
            Some(
                "Uşak 1 koruyucu bir limiti değiştirmek istiyor: Ekip mesaj hızı, 30 messages/h → \
                 60 messages/h. İzin verilsin mi?"
            )
        );
        // With its values in parts: in the user's words; the hub's for a part not known here.
        let mut parts = args("protective");
        parts["oldParts"] = json!([{"n": 30, "unit": "messages_per_hour"}]);
        parts["newParts"] = json!([{"unit": "no_limit"}]);
        assert_eq!(
            ask(Lang::Tr, &parts).as_deref(),
            Some(
                "Uşak 1 koruyucu bir limiti değiştirmek istiyor: team.sendRate, 30 mesaj/sa → \
                 sınır yok. İzin verilsin mi?"
            )
        );
        parts["newParts"] = json!([{"n": 1, "unit": "parsecs"}]);
        assert_eq!(
            ask(Lang::Tr, &parts).as_deref(),
            Some(
                "Uşak 1 koruyucu bir limiti değiştirmek istiyor: team.sendRate, 30 mesaj/sa → \
                 60 messages/h. İzin verilsin mi?"
            )
        );
        assert_eq!(
            ask(Lang::En, &parts).as_deref(),
            Some(
                "Uşak 1 wants to change a protective limit: team.sendRate from 30 messages/h to \
                 60 messages/h. Allow?"
            )
        );
        // Not known here: the hub's title is said instead.
        assert_eq!(ask(Lang::Tr, &args("neutral")), None);
        for part in ["key", "class", "old", "new", "fromName"] {
            let mut cut = args("protective");
            cut.as_object_mut().unwrap().remove(part);
            assert_eq!(ask(Lang::Tr, &cut), None, "{part}");
        }
    }

    #[test]
    fn its_answers_and_its_closed_lines_are_the_more_items_cards() {
        assert_eq!(answer(Lang::Tr, "allow_once"), Some("İzin Ver"));
        assert_eq!(answer(Lang::Tr, "reject_once"), Some("Reddet"));
        assert_eq!(answer(Lang::En, "allow_once"), Some("Allow"));
        assert_eq!(answer(Lang::En, "reject_once"), Some("Deny"));
        assert_eq!(answer(Lang::Tr, "allow_always"), None);
        assert_eq!(
            closed(Lang::Tr, "expired", "timeout"),
            "Reddedildi (cevap gelmedi)"
        );
        assert_eq!(
            closed(Lang::Tr, "expired", "restart"),
            "Reddedildi (Faustian yeniden başladı)"
        );
        assert_eq!(
            closed(Lang::Tr, "cancelled", ""),
            "İptal (sohbet kapatıldı)"
        );
    }
}
