//! What the scene reads from the page and decides from it (pure, tested on every OS).

use serde_json::Value;

/// Evaluated in the page: what the user sees of the chat and the text box.
pub const PROBE_JS: &str = "JSON.stringify({ log: (document.getElementById('log') || {}).innerText || '', \
     input: (document.getElementById('input') || {}).value || '', \
     bar: (document.getElementById('bar') || {}).innerText || '' })";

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
