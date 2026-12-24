//! `status` and `chats`: the same words, tables and JSON documents as v2's cli/faustian.js.

use crate::link::{Link, LinkError};
use serde_json::{json, Map, Value};
use std::path::Path;
use std::time::Duration;

use crate::codes::{self, EXIT_OK};
const T: Duration = Duration::from_secs(10);

/// v2 `table()`: columns padded to the widest cell plus two; the last column is left as it is.
pub fn table(rows: &[Vec<String>]) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let cols = rows[0].len();
    let widths: Vec<usize> = (0..cols)
        .map(|i| {
            rows.iter()
                .map(|r| r.get(i).map(|s| s.chars().count()).unwrap_or(0))
                .max()
                .unwrap_or(0)
        })
        .collect();
    let mut out = String::new();
    for r in rows {
        let mut line = String::new();
        for (i, cell) in r.iter().enumerate() {
            line.push_str(cell);
            if i + 1 < r.len() {
                let pad = widths[i] - cell.chars().count() + 2;
                line.push_str(&" ".repeat(pad));
            }
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

fn doc(fields: Value) -> String {
    let mut m = Map::new();
    m.insert("v".into(), json!(1));
    if let Value::Object(f) = fields {
        for (k, v) in f {
            m.insert(k, v);
        }
    }
    Value::Object(m).to_string()
}

fn plural(n: u64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn state_word(s: &str) -> String {
    match s {
        "running" => "working".into(),
        "permission" => "waiting for permission".into(),
        other => other.into(),
    }
}

fn str_of(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

/// v2 platform.tildePath: the home folder written as `~`.
fn tilde(p: &str, home: &Path) -> String {
    let h = home.to_string_lossy();
    if p == h {
        "~".into()
    } else if let Some(rest) = p.strip_prefix(h.as_ref()) {
        // either separator: a Windows path says "\work", v2's tildePath keeps it as written
        if rest.starts_with('/') || rest.starts_with('\\') {
            format!("~{rest}")
        } else {
            p.into()
        }
    } else {
        p.into()
    }
}

pub fn status(link: &mut Link, json_out: bool) -> Result<i32, LinkError> {
    let st = link.call(codes::status_op(), json!({}), Duration::from_secs(5))?;
    let windows = st["windows"].as_array().cloned().unwrap_or_default();
    if windows.is_empty() {
        if json_out {
            println!("{}", doc(json!({"running": false})));
        } else {
            println!("Faustian is not running.");
        }
        return Ok(codes::EXIT_NOT_RUNNING);
    }
    let chats = link.call(codes::chats_op(), json!({}), T)?;
    let list = chats.as_array().cloned().unwrap_or_default();
    let count = |s: &str| list.iter().filter(|c| c["state"] == s).count() as u64;
    let phone = st["phone"].as_bool().unwrap_or(false);
    if json_out {
        println!(
            "{}",
            doc(json!({
                "running": true,
                "protocol": st["protocol"].as_u64().unwrap_or(0),
                "phone": phone,
                "windows": windows,
                "chats": {"total": list.len(), "working": count("running"), "waiting": count("permission"), "idle": count("idle")},
            }))
        );
        return Ok(EXIT_OK);
    }
    println!(
        "Faustian is running: {}, {} ({} working, {} waiting for permission).",
        plural(windows.len() as u64, "window", "windows"),
        plural(list.len() as u64, "chat", "chats"),
        count("running"),
        count("permission")
    );
    println!("Phone access is {}.", if phone { "on" } else { "off" });
    let rows: Vec<Vec<String>> = windows
        .iter()
        .map(|w| {
            let label = if str_of(&w["label"]).is_empty() {
                str_of(&w["id"])
            } else {
                str_of(&w["label"])
            };
            vec![
                format!("  {label}"),
                plural(w["chats"].as_u64().unwrap_or(0), "chat", "chats"),
            ]
        })
        .collect();
    print!("{}", table(&rows));
    Ok(EXIT_OK)
}

pub fn chats(link: &mut Link, home: &Path, json_out: bool) -> Result<i32, LinkError> {
    let list = link.call(codes::chats_op(), json!({}), T)?;
    let list = list.as_array().cloned().unwrap_or_default();
    if json_out {
        println!("{}", doc(json!({"chats": list})));
        return Ok(EXIT_OK);
    }
    if list.is_empty() {
        eprintln!("No open chats.");
        return Ok(EXIT_OK);
    }
    let mut rows: Vec<Vec<String>> = vec![["CHAT", "AGENT", "STATE", "PROJECT", "TITLE"]
        .iter()
        .map(|s| s.to_string())
        .collect()];
    for x in &list {
        let state = str_of(&x["state"]);
        let mut st = state_word(&state);
        if x["autoApprove"].as_bool() == Some(true) {
            st.push_str(" auto");
        }
        let project = if str_of(&x["project"]).is_empty() {
            tilde(&str_of(&x["folder"]), home)
        } else {
            str_of(&x["project"])
        };
        rows.push(vec![
            str_of(&x["nickname"]),
            format!("{}/{}", str_of(&x["toolName"]), str_of(&x["account"])),
            st,
            project,
            str_of(&x["title"]),
        ]);
    }
    print!("{}", table(&rows));
    Ok(EXIT_OK)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tilde_keeps_the_separator_as_written() {
        let home = Path::new("/h/me");
        assert_eq!(tilde("/h/me", home), "~");
        assert_eq!(tilde("/h/me/work", home), "~/work");
        assert_eq!(tilde("/h/meal", home), "/h/meal");
        let win = Path::new(r"C:\nf7h\a");
        assert_eq!(tilde(r"C:\nf7h\a\work", win), r"~\work");
    }

    #[test]
    fn table_pads_like_v2() {
        let rows = vec![
            vec!["A".to_string(), "B".to_string(), "C".to_string()],
            vec!["Şaşkın".to_string(), "x".to_string(), "y".to_string()],
        ];
        assert_eq!(table(&rows), "A       B  C\nŞaşkın  x  y\n");
    }
}
