//! `faustiand ask [--account ID] [--folder DIR] [--timeout-s N] [--allow] TEXT`: start the hub
//! when it is not running (faustian-hub-client's `ensure_running`, with this program as
//! faustiand), open a chat with an agent, send TEXT, print the agent's answer as it streams, exit
//! when the turn ends. The agent's permission questions are rejected; with `--allow` they are
//! asked to be allowed once, which the hub refuses (only the proven window allows, plan/19 §3),
//! so the run ends with exit 1. Each is named on stderr. Exit 0 when the turn ended, 1 when the chat failed (its
//! notices go to stderr), 2 for usage.

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_link::StreamItem;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

pub struct AskOpts {
    pub account: String,
    pub folder: PathBuf,
    pub text: String,
    pub timeout: Duration,
    /// Answer permission questions "allow once" (else "reject").
    pub allow: bool,
}

pub fn parse(args: &[String]) -> Result<AskOpts, String> {
    let mut account = "claude".to_string();
    let mut folder = std::env::current_dir().map_err(|e| e.to_string())?;
    let mut timeout = Duration::from_secs(300);
    let mut allow = false;
    let mut words = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--account" => account = it.next().ok_or("--account needs an id")?.clone(),
            "--folder" => folder = it.next().ok_or("--folder needs a folder")?.into(),
            "--timeout-s" => {
                let s = it
                    .next()
                    .and_then(|v| v.parse().ok())
                    .ok_or("--timeout-s needs a number")?;
                timeout = Duration::from_secs(s);
            }
            "--allow" => allow = true,
            w => words.push(w.to_string()),
        }
    }
    if words.is_empty() {
        return Err("no message given".into());
    }
    let folder =
        std::fs::canonicalize(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    Ok(AskOpts {
        account,
        folder,
        text: words.join(" "),
        timeout,
        allow,
    })
}

/// What the answer printed so far is made of (one chat's items, by `n`).
#[derive(Default)]
pub struct Printer {
    kinds: HashMap<u64, String>,
    pub notices: Vec<String>,
    pub state: String,
    pub ran: bool,
    /// Permission questions seen open and not taken yet: (item id, title, options).
    pub questions: Vec<(String, String, Vec<Value>)>,
}

impl Printer {
    /// Reads one `chat.delta`; agent text goes to `out`.
    pub fn delta(&mut self, d: &Value, out: &mut impl Write) {
        for op in d["ops"].as_array().into_iter().flatten() {
            match op["op"].as_str() {
                Some("upsert") => {
                    let item = &op["item"];
                    let n = item["n"].as_u64().unwrap_or(0);
                    let kind = item["kind"].as_str().unwrap_or("").to_string();
                    let text = item["text"].as_str().unwrap_or("");
                    match kind.as_str() {
                        "agent" => {
                            let _ = write!(out, "{text}");
                        }
                        "notice" => self.notices.push(text.to_string()),
                        "permission" if item["state"] == "open" => self.questions.push((
                            item["id"].as_str().unwrap_or("").to_string(),
                            item["title"].as_str().unwrap_or("").to_string(),
                            item["options"].as_array().cloned().unwrap_or_default(),
                        )),
                        _ => {}
                    }
                    self.kinds.insert(n, kind);
                }
                Some("text") => {
                    let n = op["n"].as_u64().unwrap_or(0);
                    if self.kinds.get(&n).map(String::as_str) == Some("agent") {
                        let _ = write!(out, "{}", op["add"].as_str().unwrap_or(""));
                    }
                }
                _ => {}
            }
        }
        let _ = out.flush();
        if let Some(s) = d["meta"]["state"].as_str() {
            if s == "running" {
                self.ran = true;
            }
            self.state = s.to_string();
        }
    }

    /// The option to answer a question with: the first of `kind`, else `None`.
    pub fn pick(options: &[Value], allow: bool) -> Option<String> {
        let kind = if allow { "allow_once" } else { "reject_once" };
        options
            .iter()
            .find(|o| o["kind"] == kind)
            .and_then(|o| o["id"].as_str())
            .map(str::to_string)
    }

    /// The turn this command started is over (or the chat failed).
    pub fn done(&self) -> bool {
        self.state == "failed" || (self.ran && self.state == "idle")
    }
}

pub fn run(root: Root, opts: AskOpts) -> i32 {
    let rt = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("faustiand ask: {e}");
            return 1;
        }
    };
    rt.block_on(async move {
        match tokio::time::timeout(opts.timeout, ask(root, &opts)).await {
            Ok(Ok(code)) => code,
            Ok(Err(e)) => {
                eprintln!("faustiand ask: {e}");
                1
            }
            Err(_) => {
                eprintln!(
                    "faustiand ask: no end of the turn in {} s",
                    opts.timeout.as_secs()
                );
                1
            }
        }
    })
}

async fn ask(root: Root, opts: &AskOpts) -> Result<i32, String> {
    let mut hub = HubOpts::new(root, "faustiand-ask").may_start(true);
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    hub.starter.program = Some(HubProgram::new(me));
    let client = HubClient::connect(hub).await.map_err(|e| e.to_string())?;
    let started = client
        .call_raw(
            "agent.start",
            json!({"account": opts.account, "folder": opts.folder.to_string_lossy()}),
        )
        .await
        .map_err(|e| format!("agent.start: {e}"))?;
    let chat = started["chat"]
        .as_str()
        .ok_or("agent.start gave no chat")?
        .to_string();
    let (page, mut events) = client
        .subscribe_chat(&chat)
        .await
        .map_err(|e| format!("chat.subscribe: {e}"))?;
    let mut p = Printer::default();
    if let Some(s) = page["meta"]["state"].as_str() {
        p.state = s.to_string();
    }
    if let Err(e) = client
        .call_raw("chat.send", json!({"chat": chat, "text": opts.text}))
        .await
    {
        // The chat may have failed before the message (no sign-in, no adapter): say why.
        let page = client
            .call_raw("chat.page", json!({"chat": chat}))
            .await
            .unwrap_or_default();
        for item in page["items"].as_array().into_iter().flatten() {
            if item["kind"] == "notice" {
                eprintln!("{}", item["text"].as_str().unwrap_or(""));
            }
        }
        return Err(format!("chat.send: {e}"));
    }
    // What counts now is how this message goes (a chat that failed before tries again).
    p.state.clear();
    let mut out = std::io::stdout();
    while !p.done() {
        match events.next().await {
            Some(StreamItem::Event(ev)) if ev.event == "chat.delta" => {
                p.delta(&Value::Object(ev.data), &mut out);
                for (item, title, options) in std::mem::take(&mut p.questions) {
                    let Some(option) = Printer::pick(&options, opts.allow) else {
                        eprintln!(
                            "faustiand ask: the agent asks to run {title}; no option to answer with"
                        );
                        continue;
                    };
                    let how = if opts.allow {
                        "allowed once"
                    } else {
                        "refused"
                    };
                    eprintln!("faustiand ask: the agent asks to run {title}: {how}");
                    client
                        .call_raw(
                            "permission.answer",
                            json!({"chat": chat, "item": item, "option": option}),
                        )
                        .await
                        .map_err(|e| format!("permission.answer: {e}"))?;
                }
            }
            Some(StreamItem::End(e)) | Some(StreamItem::Disconnected(e)) => {
                return Err(format!("the hub went away: {e}"));
            }
            Some(_) => {}
            None => return Err("the stream ended".into()),
        }
    }
    let _ = writeln!(out);
    for n in &p.notices {
        eprintln!("[{n}]");
    }
    // Give the hub a moment to see the close cleanly.
    client.close().await;
    tokio::time::sleep(Duration::from_millis(10)).await;
    Ok(if p.state == "failed" { 1 } else { 0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_printer_prints_agent_text_and_ends_with_the_turn() {
        let mut p = Printer::default();
        let mut out = Vec::new();
        let ds = [
            json!({"ops": [{"op": "upsert", "item": {"kind": "user", "n": 0, "text": "hi"}}]}),
            json!({"ops": [], "meta": {"state": "running"}}),
            json!({"ops": [{"op": "upsert", "item": {"kind": "agent", "n": 1, "text": "Hel"}}]}),
            json!({"ops": [{"op": "text", "n": 1, "field": "text", "at": 3, "add": "lo"}]}),
            json!({"ops": [{"op": "upsert", "item": {"kind": "notice", "n": 2, "text": "Tool: x"}}]}),
        ];
        for d in &ds {
            p.delta(d, &mut out);
            assert!(!p.done());
        }
        p.delta(&json!({"ops": [], "meta": {"state": "idle"}}), &mut out);
        assert!(p.done());
        assert_eq!(String::from_utf8(out).unwrap(), "Hello");
        assert_eq!(p.notices, ["Tool: x"]);
    }

    #[test]
    fn idle_before_the_turn_ran_is_not_the_end() {
        let mut p = Printer::default();
        p.delta(
            &json!({"ops": [], "meta": {"state": "idle"}}),
            &mut Vec::new(),
        );
        assert!(!p.done());
    }
}
