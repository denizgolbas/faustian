//! dvvkc0's more-items question: an agent wants to make or change more work items than it may
//! (more than 50 in one call, or past 200 made in its chat), and the hub puts a question in its
//! own chat. It is a permission item (`kind: "permission"`) with `code: "more_items"` and
//! `args: {what: "call" | "chat" | "nested", count, most, fromName}` (`nested`: a team agent's
//! start past the deepest chain, plan/18 `agents.nestedStart`); its `title` is the hub's English
//! sentence (v2's), kept only as a fallback. Here the page gets what it shows of it, as
//! [`crate::reach`]'s card: what the agent wants (the card's head), its two answers ("İzin
//! Ver", "Reddet") and why a question closed with no answer (the reach card's lines, but
//! "Reddedildi" when the hub started again: the agent is refused then). The
//! words are [`crate::notice`]'s, their one source, in both languages.

use crate::notice;
use crate::outcome::Lang;
use serde_json::Value;

/// The item's `code`.
pub const CODE: &str = "more_items";

/// What the agent wants, for the card's head: "Uşak 1, tek seferde 60 iş kalemini değiştirmek
/// istiyor. İzin verilsin mi?" None for args this page does not know (the hub's `title` is said
/// then).
pub fn ask(lang: Lang, args: &Value) -> Option<String> {
    notice::words_in(lang, CODE, args)
}

/// An answer's words by its kind.
pub fn answer(lang: Lang, kind: &str) -> Option<&'static str> {
    notice::reach_option_in(lang, CODE, kind)
}

/// Why a question closed with no one's answer, as its decision: the chat was closed (`state:
/// "cancelled"`), the hub started again (`decidedBy: "restart"`, refused), or no answer came in
/// time (`"timeout"`, and a why not known here).
pub fn closed(lang: Lang, state: &str, decided_by: &str) -> &'static str {
    let why = match state {
        "cancelled" => "cancelled",
        _ => decided_by,
    };
    notice::more_closed_in(lang, why)
        .or_else(|| notice::more_closed_in(lang, "timeout"))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn what_an_agent_past_the_items_limits_wants_is_said_in_both_languages() {
        let args = |what: &str, count: u64| json!({"what": what, "count": count, "most": 50, "fromName": "Uşak 1"});
        assert_eq!(
            ask(Lang::Tr, &args("call", 60)).as_deref(),
            Some("Uşak 1, tek seferde 60 iş kalemini değiştirmek istiyor. İzin verilsin mi?")
        );
        assert_eq!(
            ask(Lang::Tr, &args("chat", 200)).as_deref(),
            Some(
                "Uşak 1, bu sohbette oluşturduğu iş kalemlerini 200 yapmak üzere. Daha fazla \
                 oluştursun mu?"
            )
        );
        assert_eq!(
            ask(Lang::En, &args("call", 60)).as_deref(),
            Some("Uşak 1 wants to change 60 work items in one go. Allow?")
        );
        assert_eq!(
            ask(Lang::En, &args("chat", 200)).as_deref(),
            Some(
                "Uşak 1 is about to reach 200 work items created in this chat. Let it create more?"
            )
        );
        assert_eq!(
            ask(Lang::Tr, &args("nested", 3)).as_deref(),
            Some(
                "Uşak 1 başka bir ajan tarafından başlatıldı ve kendisi de ajan başlatmak \
                 istiyor. İzin verilsin mi?"
            )
        );
        assert_eq!(
            ask(Lang::En, &args("nested", 3)).as_deref(),
            Some("Uşak 1 was started by another agent and wants to start an agent itself. Allow?")
        );
        // Not known here: the hub's title is said instead.
        assert_eq!(ask(Lang::Tr, &args("else", 60)), None);
        assert_eq!(ask(Lang::Tr, &json!({"what": "call", "count": 60})), None);
        assert_eq!(
            ask(Lang::Tr, &json!({"what": "call", "fromName": "Uşak 1"})),
            None
        );
    }

    #[test]
    fn its_answers_have_v2s_words() {
        assert_eq!(answer(Lang::Tr, "allow_once"), Some("İzin Ver"));
        assert_eq!(answer(Lang::Tr, "reject_once"), Some("Reddet"));
        assert_eq!(answer(Lang::En, "allow_once"), Some("Allow"));
        assert_eq!(answer(Lang::En, "reject_once"), Some("Deny"));
        assert_eq!(answer(Lang::Tr, "allow_always"), None);
    }

    #[test]
    fn a_question_closed_by_a_restart_says_it_was_refused() {
        assert_eq!(
            closed(Lang::Tr, "expired", "restart"),
            "Reddedildi (Faustian yeniden başladı)"
        );
        assert_eq!(
            closed(Lang::En, "expired", "restart"),
            "Denied (Faustian started again)"
        );
        assert_eq!(
            closed(Lang::Tr, "expired", "timeout"),
            "Reddedildi (cevap gelmedi)"
        );
        assert_eq!(
            closed(Lang::Tr, "cancelled", ""),
            "İptal (sohbet kapatıldı)"
        );
        assert_eq!(
            closed(Lang::Tr, "expired", "else"),
            "Reddedildi (cevap gelmedi)"
        );
    }
}
