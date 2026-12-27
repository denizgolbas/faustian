//! b3's reach question: an agent (A) wants to reach a chat outside its work (B), and the hub
//! puts a question in B's chat. It is a permission item (`kind: "permission"`) with `code:
//! "reach_ask"` and `args: {from, fromName, op, …}`; its `title` is the hub's English sentence,
//! kept only as a fallback. Here the page gets what it shows of it: what A wants (the card's
//! head), a message's first words under it, its three answers ("1 saat izin ver", since an
//! allowed reach lasts an hour), and why a question closed with no answer (`state: "expired"`,
//! or `"cancelled"` when a chat of the two was closed). The words themselves are
//! [`crate::notice`]'s (Uşak 93's, h5mf9j), their one source, in both languages.

use crate::notice;
use crate::outcome::Lang;
use serde_json::Value;

/// The item's `code`.
pub const CODE: &str = "reach_ask";

/// What A wants of this chat, for the card's head: "Sohbet 1 bu sohbetin mesajlarını okumak
/// istiyor." None for an `op` this page does not know (the hub's `title` is said then).
pub fn ask(lang: Lang, args: &Value) -> Option<String> {
    notice::words_in(lang, CODE, args)
}

/// What with, under the head: a message's first words (the hub cuts them at 300 characters).
/// None for the others: the settings asked for are said in the head.
pub fn detail(args: &Value) -> Option<String> {
    match args["op"].as_str()? {
        "message" => args["text"]
            .as_str()
            .filter(|t| !t.is_empty())
            .map(str::to_string),
        _ => None,
    }
}

/// An answer's words by its kind: an allowed reach lasts an hour, so not v2's "Bir kez izin ver".
pub fn answer(lang: Lang, kind: &str) -> Option<&'static str> {
    notice::reach_option_in(lang, CODE, kind)
}

/// Why a question closed with no one's answer, as its decision: a chat of the two was closed
/// (`state: "cancelled"`), the hub started again (`decidedBy: "restart"`), or no answer came in
/// time (`"timeout"`, and a why not known here).
pub fn closed(lang: Lang, state: &str, decided_by: &str) -> &'static str {
    let why = match state {
        "cancelled" => "cancelled",
        _ => decided_by,
    };
    notice::reach_closed_in(lang, why)
        .or_else(|| notice::reach_closed_in(lang, "timeout"))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn what_an_agent_wants_is_said_in_both_languages() {
        let args = |op: &str| json!({"from": "w:a", "fromName": "Sohbet 1", "op": op});
        assert_eq!(
            ask(Lang::Tr, &args("read")).as_deref(),
            Some("Sohbet 1 bu sohbetin mesajlarını okumak istiyor.")
        );
        assert_eq!(
            ask(Lang::En, &args("message")).as_deref(),
            Some("Sohbet 1 wants to send this chat a message.")
        );
        assert_eq!(
            ask(Lang::Tr, &args("stop")).as_deref(),
            Some("Sohbet 1 bu sohbette süren turu durdurmak istiyor.")
        );
        let flag = json!({"fromName": "Sohbet 1", "op": "flag", "flag": "starred", "on": false});
        assert_eq!(
            ask(Lang::Tr, &flag).as_deref(),
            Some("Sohbet 1 bu sohbeti takipten çıkarmak istiyor.")
        );
        let flag = json!({"fromName": "Chat 1", "op": "flag", "flag": "important", "on": true});
        assert_eq!(
            ask(Lang::En, &flag).as_deref(),
            Some("Chat 1 wants to mark this chat important.")
        );
        let option = json!({"fromName": "Sohbet 1", "op": "option",
            "settings": {"model": "opus", "mode": "plan"}, "names": {"model": "Opus", "mode": "Plan"}});
        assert_eq!(
            ask(Lang::Tr, &option).as_deref(),
            Some("Sohbet 1 bu sohbetin ayarlarını değiştirmek istiyor: model Opus, kip Önce plan.")
        );
        // Not known here: the hub's title is said instead.
        assert_eq!(ask(Lang::Tr, &args("rename")), None);
        assert_eq!(ask(Lang::Tr, &json!({"op": "read"})), None);
    }

    #[test]
    fn a_message_and_the_settings_asked_for_are_said_under_the_head() {
        let message = json!({"op": "message", "text": "Testleri koştur…"});
        assert_eq!(detail(&message).as_deref(), Some("Testleri koştur…"));
        // The settings are said in the head now: nothing under it.
        let option = json!({"op": "option", "settings": {"model": "opus", "mode": "plan"},
            "names": {"model": "Opus", "mode": "Plan"}});
        assert_eq!(detail(&option), None);
        assert_eq!(detail(&json!({"op": "read"})), None);
    }

    #[test]
    fn the_answers_and_a_closed_question_have_their_words() {
        assert_eq!(answer(Lang::Tr, "allow_once"), Some("1 saat izin ver"));
        assert_eq!(answer(Lang::En, "allow_always"), Some("Always allow"));
        assert_eq!(answer(Lang::Tr, "reject_once"), Some("Reddet"));
        assert_eq!(answer(Lang::Tr, "reject_always"), None);
        assert_eq!(
            closed(Lang::Tr, "expired", "timeout"),
            "Reddedildi (cevap gelmedi)"
        );
        assert_eq!(
            closed(Lang::En, "expired", "restart"),
            "Closed (Faustian started again)"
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
