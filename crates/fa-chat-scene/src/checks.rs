//! What the scene reads from the page and decides from it (pure, tested on every OS).

use serde_json::Value;

/// Evaluated in the page: what the user sees of the chat and the text box.
pub const PROBE_JS: &str = "JSON.stringify({ log: (document.getElementById('log') || {}).innerText || '', \
     input: (document.getElementById('input') || {}).value || '', \
     bar: (document.getElementById('bar') || {}).innerText || '', \
     dot: (() => { const d = document.querySelector('#bar .dot'); \
       return d ? { style: d.getAttribute('style') || '', bg: getComputedStyle(d).backgroundColor } : null; })() })";

/// The account dot's colour for a claude account: v2 writes it as `style="background:#d97757"`
/// (its TOOL_COLORS); without the attribute the dot has the stylesheet's grey.
pub const CLAUDE_DOT: &str = "rgb(217, 119, 87)";

/// The page's style attribute took effect: the dot carries one and is drawn in its colour.
pub fn styled(seen: &Seen, want: &str) -> bool {
    !seen.dot_style.is_empty() && seen.dot_bg == want
}

/// Typed into v2's text box and sent with Enter, as a user would.
pub fn type_and_send(text: &str) -> String {
    format!(
        "(() => {{ const i = document.getElementById('input'); i.value = {}; \
         i.dispatchEvent(new Event('input', {{ bubbles: true }})); \
         i.dispatchEvent(new KeyboardEvent('keydown', {{ key: 'Enter', bubbles: true }})); }})()",
        Value::from(text)
    )
}

/// Typed into the box and left there (a half-written message).
pub fn type_only(text: &str) -> String {
    format!(
        "(() => {{ const i = document.getElementById('input'); i.value = {}; \
         i.dispatchEvent(new Event('input', {{ bubbles: true }})); }})()",
        Value::from(text)
    )
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Seen {
    pub log: String,
    pub input: String,
    pub bar: String,
    /// The account dot's `style` attribute and its computed background.
    pub dot_style: String,
    pub dot_bg: String,
}

pub fn parse_probe(json: &str) -> Option<Seen> {
    // evaluate_script_with_callback gives the result as JSON: a string holding our JSON.
    let v: Value = serde_json::from_str(json).ok()?;
    let v: Value = match v {
        Value::String(s) => serde_json::from_str(&s).ok()?,
        v => v,
    };
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    Some(Seen {
        log: s("log"),
        input: s("input"),
        bar: s("bar"),
        dot_style: v["dot"]["style"].as_str().unwrap_or("").to_string(),
        dot_bg: v["dot"]["bg"].as_str().unwrap_or("").to_string(),
    })
}

/// The agent texts one `chat.update` body carries.
pub fn agent_texts(update: &Value) -> Vec<String> {
    update["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|i| i["kind"] == "agent")
        .filter_map(|i| i["text"].as_str().map(str::to_string))
        .collect()
}

/// The answer streamed: several distinct texts, each adding to the one before, ending with
/// `want`.
pub fn streamed(pieces: &[String], want: &str) -> Result<(), String> {
    if pieces.last().map(String::as_str) != Some(want) {
        return Err(format!(
            "the last piece is {:?}, not {want:?}",
            pieces.last()
        ));
    }
    if pieces.len() < 2 {
        return Err(format!("one piece only: {pieces:?}"));
    }
    match pieces.windows(2).find(|w| !w[1].starts_with(&w[0])) {
        Some(w) => Err(format!("{:?} does not continue {:?}", w[1], w[0])),
        None => Ok(()),
    }
}
