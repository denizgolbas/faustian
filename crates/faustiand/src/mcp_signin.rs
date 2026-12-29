//! MCP sign-in cards (v2's `signin` item): Claude Code gives an MCP server that needs a sign-in
//! a stand-in tool, `mcp__<server>__authenticate`. The agent calls it when it needs the server,
//! and the tool's output has the server's sign-in page (an OAuth authorization address, whose
//! answer goes to Claude Code's own listener on this computer: no token passes Faustian). That
//! address becomes a card: "Giriş yap" opens it in the user's browser, "Geç" skips it.
//!
//! The address carries the sign-in's one-time values (`state`, the PKCE challenge), so it is
//! kept in the hub's memory only ([`crate::chats::Chat::sign_ins`]). The card says only its host.
//! Wherever the address shows in the chat (the tool's output, the agent's words about it), it is
//! replaced by `https://<host>/…` before anything is kept, saved or sent. The only one it goes
//! to is the window that opens it (`chat.signin`'s answer).

use serde_json::{Map, Value, json};

/// The server of Claude Code's stand-in sign-in tool `mcp__<server>__authenticate`.
pub fn auth_server(tool: &str) -> Option<&str> {
    tool.strip_prefix("mcp__")?
        .strip_suffix("__authenticate")
        .filter(|s| !s.is_empty())
}

/// The first web address in `text` (v2's `https?://` up to a space, `<`, `>`, a quote or a
/// backtick), when it has a host.
pub fn first_url(text: &str) -> Option<String> {
    let at = text.find("https://").or_else(|| text.find("http://"))?;
    let url: String = text[at..]
        .chars()
        .take_while(|c| !c.is_whitespace() && !matches!(c, '<' | '>' | '"' | '\'' | '`'))
        .collect();
    let url = url
        .trim_end_matches(['.', ',', ')', ']', ';', ':'])
        .to_string();
    host_of(&url).map(|_| url)
}

/// The host of a web address: no scheme, user, port, path, query or fragment; lower case.
pub fn host_of(url: &str) -> Option<String> {
    let rest = url.split_once("://")?.1;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority.rsplit('@').next().unwrap_or("");
    let host = match host.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(""),
        None => host.split(':').next().unwrap_or(""),
    };
    let ok = !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'));
    ok.then(|| host.to_ascii_lowercase())
}

/// What stands for a sign-in address wherever it would show: its scheme and host only.
pub fn masked(url: &str) -> String {
    let scheme = url.split_once("://").map_or("https", |(s, _)| s);
    format!("{scheme}://{}/…", host_of(url).unwrap_or_default())
}

/// `text` with each of `urls` in it masked ([`masked`]); `None` when none is in it.
pub fn hide(text: &str, urls: &[String]) -> Option<String> {
    let mut out: Option<String> = None;
    for url in urls.iter().filter(|u| !u.is_empty()) {
        let now = out.as_deref().unwrap_or(text);
        if now.contains(url.as_str()) {
            out = Some(now.replace(url.as_str(), &masked(url)));
        }
    }
    out
}

/// The tool's name as an ACP `tool_call` or `tool_call_update` says it (as
/// [`crate::tools::merge`] reads it).
pub fn tool_name(update: &Value) -> Option<&str> {
    update["name"]
        .as_str()
        .or_else(|| update["_meta"]["claudeCode"]["toolName"].as_str())
        .filter(|n| !n.is_empty())
}

/// The text of an update's output (`content` of type `content`), all of it.
pub fn output_text(update: &Value) -> String {
    let Some(content) = update["content"].as_array() else {
        return String::new();
    };
    content
        .iter()
        .filter(|c| c["type"] == "content")
        .filter_map(|c| c["content"]["text"].as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

/// `update` with each of `urls` masked in its output, its `rawOutput` and its title.
pub fn hide_in_update(update: &mut Value, urls: &[String]) {
    fn walk(v: &mut Value, urls: &[String]) {
        match v {
            Value::String(s) => {
                if let Some(h) = hide(s, urls) {
                    *s = h;
                }
            }
            Value::Array(a) => a.iter_mut().for_each(|x| walk(x, urls)),
            Value::Object(o) => o.values_mut().for_each(|x| walk(x, urls)),
            _ => {}
        }
    }
    for key in ["content", "rawOutput", "title"] {
        if let Some(v) = update.get_mut(key) {
            walk(v, urls);
        }
    }
}

/// A sign-in card's fields (`kind: "signin"`, the schema's `SigninItem`), with no address:
/// `server`, `prefix` (its tools' names begin so: the first one used says the sign-in went
/// through), `host` (where the page is), `toolId` (the tool that gave it) and `state` `ask`.
pub fn card(server: &str, host: &str, tool_id: &str) -> Map<String, Value> {
    let card = json!({
        "kind": "signin", "server": server, "prefix": format!("mcp__{server}__"),
        "host": host, "toolId": tool_id, "state": "ask",
    });
    card.as_object().cloned().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "https://Auth.Example.com:8443/oauth/authorize?response_type=code&client_id=c1&state=st4te&code_challenge=ch";

    /// Only the stand-in tool names a server; the address is the first one, without the
    /// sentence's end; the host has no port, user, path or query; the mask keeps the host only.
    #[test]
    fn a_sign_in_address_is_found_and_shows_its_host_only() {
        assert_eq!(auth_server("mcp__linear__authenticate"), Some("linear"));
        assert_eq!(auth_server("mcp__a__b__authenticate"), Some("a__b"));
        for other in [
            "mcp____authenticate",
            "mcp__linear__list",
            "Bash",
            "authenticate",
        ] {
            assert_eq!(auth_server(other), None, "{other}");
        }
        let said = format!("Open this page to sign in: {URL}. Then come back.");
        assert_eq!(first_url(&said).as_deref(), Some(URL));
        assert_eq!(first_url(&format!("(<{URL}>)")).as_deref(), Some(URL));
        assert_eq!(first_url("no address here"), None);
        assert_eq!(first_url("https:// nothing"), None);
        assert_eq!(host_of(URL).as_deref(), Some("auth.example.com"));
        assert_eq!(
            host_of("https://me:pw@mcp.example.org/x").as_deref(),
            Some("mcp.example.org")
        );
        assert_eq!(host_of("https://[::1]:3000/cb").as_deref(), Some("::1"));
        assert_eq!(masked(URL), "https://auth.example.com/…");
        let hidden = hide(&said, &[URL.to_string()]).unwrap();
        assert_eq!(
            hidden,
            "Open this page to sign in: https://auth.example.com/…. Then come back."
        );
        for part in [
            "oauth",
            "authorize",
            "client_id",
            "c1",
            "st4te",
            "8443",
            "?",
        ] {
            assert!(!hidden.contains(part), "{part} in {hidden}");
        }
        assert_eq!(hide("nothing", &[URL.to_string()]), None);

        let mut update = json!({"title": "authenticate", "content": [{"type": "content",
            "content": {"type": "text", "text": said}}], "rawOutput": {"text": URL}});
        hide_in_update(&mut update, &[URL.to_string()]);
        assert!(!update.to_string().contains("st4te"), "{update}");
        assert!(output_text(&update).contains("https://auth.example.com/…"));
    }
}
