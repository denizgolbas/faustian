//! A tool call as a chat item (`kind: "tool"`, the schema's `ToolItem`), from the agent's ACP
//! `tool_call` and each `tool_call_update` after it, merged into the same item: v2's fields
//! (`toolId, title, toolKind, status, name, input, note, locations, diffs, output`). Only the
//! fields an update carries change. `endedAt`: when the agent first said it completed or failed.

use serde_json::{Map, Value, json};

/// The longest output kept (characters); a longer one is cut, and says so.
pub const OUTPUT_MAX: usize = 20_000;

/// `rawInput` keys that name what a tool works on (a command, a file, a pattern …), first found
/// first.
const INPUT_KEYS: [&str; 17] = [
    "command",
    "Command",
    "CommandLine",
    "file_path",
    "filePath",
    "path",
    "Path",
    "AbsolutePath",
    "TargetFile",
    "pattern",
    "Pattern",
    "query",
    "Query",
    "url",
    "Url",
    "prompt",
    "Prompt",
];

/// A new tool item's fields, before the first update is merged in.
pub fn fresh(tool_id: &str) -> Map<String, Value> {
    let item = json!({
        "kind": "tool", "toolId": tool_id, "title": "", "toolKind": "other", "status": "pending",
        "input": "", "note": "", "locations": [], "diffs": [], "output": "",
    });
    item.as_object().cloned().unwrap_or_default()
}

/// Merges an ACP `tool_call` or `tool_call_update` into `item`.
pub fn merge(item: &mut Map<String, Value>, u: &Value) {
    let mut set = |k: &str, v: Value| {
        item.insert(k.into(), v);
    };
    if let Some(t) = u["title"].as_str() {
        set("title", json!(t));
    }
    if let Some(k) = u["kind"].as_str() {
        set("toolKind", json!(k));
    }
    if let Some(s) = u["status"].as_str() {
        set("status", json!(s));
    }
    let name = u["name"]
        .as_str()
        .or_else(|| u["_meta"]["claudeCode"]["toolName"].as_str())
        .filter(|n| !n.is_empty());
    if let Some(n) = name {
        set("name", json!(n));
    }
    if let Some(locations) = u["locations"].as_array() {
        let l: Vec<Value> = locations
            .iter()
            .filter_map(|l| {
                let path = l["path"].as_str().filter(|p| !p.is_empty())?;
                Some(match l["line"].as_u64() {
                    Some(line) => json!({"path": path, "line": line}),
                    None => json!({"path": path}),
                })
            })
            .collect();
        set("locations", Value::Array(l));
    }
    if u["rawInput"].is_object() {
        let raw = &u["rawInput"];
        if let Some(input) = INPUT_KEYS.iter().find_map(|k| raw[*k].as_str()) {
            set("input", json!(input));
        }
        if let Some(d) = raw["description"].as_str() {
            set("note", json!(d));
        }
    }
    if let Some(content) = u["content"].as_array() {
        let diffs: Vec<Value> = content
            .iter()
            .filter(|c| c["type"] == "diff")
            .map(|c| {
                json!({
                    "path": c["path"].as_str().unwrap_or(""),
                    "oldText": c["oldText"].as_str().unwrap_or(""),
                    "newText": c["newText"].as_str().unwrap_or(""),
                })
            })
            .collect();
        let output: Vec<String> = content
            .iter()
            .filter(|c| c["type"] == "content")
            .filter_map(|c| c["content"]["text"].as_str())
            .map(unfenced)
            .collect();
        set("diffs", Value::Array(diffs));
        set("output", json!(cut(&output.join("\n"))));
    }
    // When it ended, once (with the item's `time`, how long it took).
    if matches!(u["status"].as_str(), Some("completed" | "failed")) && !item.contains_key("endedAt")
    {
        item.insert("endedAt".into(), json!(crate::chats::now_ms()));
    }
}

/// A tool's output without the code fence around all of it (Claude Code's adapter sends a
/// command's output as "```console" … "```", in a longer fence when the output has fences of
/// its own); any other text as it is.
fn unfenced(text: &str) -> String {
    let lines: Vec<&str> = text.trim_end().split('\n').collect();
    let (Some(first), Some(last)) = (lines.first(), lines.last()) else {
        return text.to_string();
    };
    if lines.len() < 2 {
        return text.to_string();
    }
    let ch = match first.chars().next() {
        Some(c @ ('`' | '~')) => c,
        _ => return text.to_string(),
    };
    let fence = first.chars().take_while(|&c| c == ch).count();
    let info = &first[fence..];
    if fence < 3 || info.chars().any(|c| c == '`' || c.is_whitespace()) {
        return text.to_string();
    }
    let closes = last.len() >= fence && last.chars().all(|c| c == ch);
    if !closes {
        return text.to_string();
    }
    lines[1..lines.len() - 1].join("\n")
}

/// At most [`OUTPUT_MAX`] characters, with a line saying how much was left out.
fn cut(text: &str) -> String {
    let n = text.chars().count();
    if n <= OUTPUT_MAX {
        return text.to_string();
    }
    let head: String = text.chars().take(OUTPUT_MAX).collect();
    format!("{head}\n… ({} more characters)", n - OUTPUT_MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_call_and_its_updates_are_one_item() {
        let mut item = fresh("t1");
        merge(
            &mut item,
            &json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "`ls -la`",
                "kind": "execute", "status": "pending",
                "rawInput": {"command": "ls -la", "description": "List the files"},
                "_meta": {"claudeCode": {"toolName": "Bash"}}}),
        );
        assert_eq!(
            (
                &item["toolKind"],
                &item["input"],
                &item["note"],
                &item["name"]
            ),
            (
                &json!("execute"),
                &json!("ls -la"),
                &json!("List the files"),
                &json!("Bash")
            )
        );
        assert!(item.get("endedAt").is_none(), "not ended while pending");
        let before = crate::chats::now_ms();
        merge(
            &mut item,
            &json!({"toolCallId": "t1", "status": "completed",
                "content": [{"type": "content", "content": {"type": "text", "text": "```console\na\nb\n```"}}]}),
        );
        assert_eq!(item["status"], "completed");
        assert_eq!(item["output"], "a\nb", "the fence is taken off");
        assert_eq!(item["title"], "`ls -la`", "what an update leaves out stays");
        let ended = item["endedAt"].as_u64().expect("when it ended");
        assert!(ended >= before, "{ended} {before}");
        merge(
            &mut item,
            &json!({"toolCallId": "t1", "status": "completed"}),
        );
        assert_eq!(item["endedAt"], ended, "said once");

        let mut edit = fresh("t2");
        merge(
            &mut edit,
            &json!({"title": "Edit a.rs", "kind": "edit", "status": "in_progress",
                "rawInput": {"file_path": "/w/a.rs"},
                "locations": [{"path": "/w/a.rs", "line": 3}, {"path": ""}, {"path": "/w/b.rs"}],
                "content": [{"type": "diff", "path": "/w/a.rs", "oldText": "x", "newText": "y"}]}),
        );
        assert_eq!(edit["input"], "/w/a.rs");
        assert_eq!(
            edit["locations"],
            json!([{"path": "/w/a.rs", "line": 3}, {"path": "/w/b.rs"}])
        );
        assert_eq!(
            edit["diffs"],
            json!([{"path": "/w/a.rs", "oldText": "x", "newText": "y"}])
        );
        assert_eq!(edit["output"], "");
    }

    #[test]
    fn output_is_unfenced_only_when_one_fence_holds_it_all_and_is_cut_when_long() {
        assert_eq!(unfenced("````md\n```\ninner\n```\n````"), "```\ninner\n```");
        assert_eq!(unfenced("~~~\nx\n~~~\n"), "x");
        assert_eq!(unfenced("```\nnot closed"), "```\nnot closed");
        assert_eq!(unfenced("text\n```"), "text\n```");
        assert_eq!(unfenced("``` two words\nx\n```"), "``` two words\nx\n```");
        assert_eq!(unfenced("plain"), "plain");

        let long = "é".repeat(OUTPUT_MAX + 5);
        let c = cut(&long);
        assert!(c.starts_with(&"é".repeat(OUTPUT_MAX)));
        assert!(
            c.ends_with("\n… (5 more characters)"),
            "{}",
            &c[c.len() - 30..]
        );
        assert_eq!(cut("short"), "short");
    }
}
