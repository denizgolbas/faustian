//! b3's reach question: an agent (A) wants to reach a chat outside its work (B), and the hub
//! puts a question in B's chat. It is a permission item (`kind: "permission"`) with `code:
//! "reach_ask"` and `args: {from, fromName, op, …}`; its `title` is the hub's English sentence,
//! kept only as a fallback. Here it gets its words in the user's language: what A wants (the
//! card's head), what with (a message's first words, the settings asked for), its three answers
//! ("1 saat izin ver", since an allowed reach lasts an hour), and why a question no one answered
//! is closed (`state: "expired"`). The words are Uşak 93's (h5mf9j).

use crate::outcome::Lang;
use serde_json::Value;

/// The item's `code`.
pub const CODE: &str = "reach_ask";

/// What A wants of this chat, for the card's head: "Sohbet 1 bu sohbetin mesajlarını okumak
/// istiyor." None for an `op` this page does not know (the hub's `title` is said then).
pub fn ask(lang: Lang, args: &Value) -> Option<String> {
    let from = args["fromName"].as_str().filter(|s| !s.is_empty())?;
    let tr = lang == Lang::Tr;
    let what = match args["op"].as_str()? {
        "read" if tr => "bu sohbetin mesajlarını okumak istiyor.",
        "read" => "wants to read this chat's messages.",
        "message" if tr => "bu sohbete mesaj göndermek istiyor.",
        "message" => "wants to send this chat a message.",
        "stop" if tr => "bu sohbette süren turu durdurmak istiyor.",
        "stop" => "wants to stop this chat's turn.",
        "option" if tr => "bu sohbetin modelini ya da kipini değiştirmek istiyor.",
        "option" => "wants to change this chat's model or mode.",
        "flag" => {
            let on = args["on"].as_bool()?;
            match (args["flag"].as_str()?, on, tr) {
                ("starred", true, true) => "bu sohbeti yıldızlamak istiyor.",
                ("starred", false, true) => "bu sohbetin yıldızını kaldırmak istiyor.",
                ("important", true, true) => "bu sohbeti önemli olarak işaretlemek istiyor.",
                ("important", false, true) => "bu sohbetin önemli işaretini kaldırmak istiyor.",
                ("starred", true, false) => "wants to star this chat.",
                ("starred", false, false) => "wants to unstar this chat.",
                ("important", true, false) => "wants to mark this chat important.",
                ("important", false, false) => "wants to unmark this chat as important.",
                _ => return None,
            }
        }
        _ => return None,
    };
    Some(format!("{from} {what}"))
}

/// What with, under the head: a message's first words (the hub cuts them at 300 characters), or
/// the settings asked for by their names ("model: Opus · efor: yüksek"). None for the others.
pub fn detail(lang: Lang, args: &Value) -> Option<String> {
    match args["op"].as_str()? {
        "message" => args["text"]
            .as_str()
            .filter(|t| !t.is_empty())
            .map(str::to_string),
        "option" => {
            let tr = lang == Lang::Tr;
            let said: Vec<String> = [
                ("model", "model", "model"),
                ("effort", "efor", "effort"),
                ("mode", "kip", "mode"),
            ]
            .iter()
            .filter_map(|(key, tr_word, en_word)| {
                let set = &args["settings"][*key];
                if set.is_null() {
                    return None;
                }
                let name = args["names"][*key]
                    .as_str()
                    .or(set.as_str())
                    .unwrap_or_default();
                Some(format!("{}: {name}", if tr { tr_word } else { en_word }))
            })
            .collect();
            (!said.is_empty()).then(|| said.join(" · "))
        }
        _ => None,
    }
}

/// An answer's words by its kind: an allowed reach lasts an hour, so not v2's "Bir kez izin ver".
pub fn answer(lang: Lang, kind: &str) -> Option<&'static str> {
    let tr = lang == Lang::Tr;
    Some(match kind {
        "allow_once" if tr => "1 saat izin ver",
        "allow_once" => "Allow for an hour",
        "allow_always" if tr => "Her zaman izin ver",
        "allow_always" => "Always allow",
        "reject_once" if tr => "Reddet",
        "reject_once" => "Deny",
        _ => return None,
    })
}

/// Why a question no one answered is closed (`state: "expired"`), as its decision: no answer
/// came in time (`decidedBy: "timeout"`, A was refused), or the hub started again.
pub fn closed(lang: Lang, decided_by: &str) -> &'static str {
    match (decided_by, lang == Lang::Tr) {
        ("restart", true) => "Kapandı (hub yeniden başladı)",
        ("restart", false) => "Closed (the hub started again)",
        (_, true) => "Reddedildi (cevap gelmedi)",
        (_, false) => "Denied (no answer came)",
    }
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
            Some("Sohbet 1 bu sohbetin yıldızını kaldırmak istiyor.")
        );
        let flag = json!({"fromName": "Chat 1", "op": "flag", "flag": "important", "on": true});
        assert_eq!(
            ask(Lang::En, &flag).as_deref(),
            Some("Chat 1 wants to mark this chat important.")
        );
        // Not known here: the hub's title is said instead.
        assert_eq!(ask(Lang::Tr, &args("rename")), None);
        assert_eq!(ask(Lang::Tr, &json!({"op": "read"})), None);
    }

    #[test]
    fn a_message_and_the_settings_asked_for_are_said_under_the_head() {
        let message = json!({"op": "message", "text": "Testleri koştur…"});
        assert_eq!(
            detail(Lang::Tr, &message).as_deref(),
            Some("Testleri koştur…")
        );
        let option = json!({"op": "option", "settings": {"model": "opus", "mode": "plan"},
            "names": {"model": "Opus", "mode": "Plan"}});
        assert_eq!(
            detail(Lang::Tr, &option).as_deref(),
            Some("model: Opus · kip: Plan")
        );
        assert_eq!(
            detail(Lang::En, &option).as_deref(),
            Some("model: Opus · mode: Plan")
        );
        assert_eq!(detail(Lang::Tr, &json!({"op": "read"})), None);
    }

    #[test]
    fn the_answers_and_a_closed_question_have_their_words() {
        assert_eq!(answer(Lang::Tr, "allow_once"), Some("1 saat izin ver"));
        assert_eq!(answer(Lang::En, "allow_always"), Some("Always allow"));
        assert_eq!(answer(Lang::Tr, "reject_once"), Some("Reddet"));
        assert_eq!(answer(Lang::Tr, "reject_always"), None);
        assert_eq!(closed(Lang::Tr, "timeout"), "Reddedildi (cevap gelmedi)");
        assert_eq!(
            closed(Lang::En, "restart"),
            "Closed (the hub started again)"
        );
    }
}
