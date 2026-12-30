//! End to end, headless: the pane (through [`fa_chat_live::run_keeping`]) against a real `faustiand`
//! with a stand-in ACP agent. The page side is played by this test: it says `sys.ready`, sends
//! `chat.send` as v2's page would, and reads the `chat.update`s the island would get; the
//! answer must arrive streamed, in pieces, and end with the turn.
//!
//! One binary, three parts (no harness): run by cargo it is the test; with
//! `FA_CHAT_LIVE_ROLE=hub` (the hub client starts it so) it is the hub, `faustiand::daemon`;
//! started by that hub as the agent (`FAUSTIAN_TEST_ACP`, which clears the environment and sets
//! `CLAUDE_CONFIG_DIR` inside this test's folder) it is the stand-in agent.

use std::io::{BufRead, Write};
use std::time::Duration;

use fa_chat_live::{Drafts, PageIn, Views, follow_views, run_keeping};
use fa_island_proto::check_host;
use faustian_hub_client::{AppHub, HubOpts, HubProgram};
use faustian_hub_life::Root;
use s1_bridge::envelope::Envelope;
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::time::timeout;

/// In the test folder's name: tells the stand-in agent from the test.
const MARK: &str = "fachatlive";
const ROLE: &str = "FA_CHAT_LIVE_ROLE";

fn main() {
    if std::env::var(ROLE).as_deref() == Ok("hub") {
        let root = Root::from_env().expect("the client gives the hub its root");
        let opts = faustiand::daemon::Opts {
            idle: Duration::from_secs(30),
        };
        std::process::exit(faustiand::daemon::run(&root, &opts));
    }
    if std::env::var("CLAUDE_CONFIG_DIR").is_ok_and(|d| d.contains(MARK)) {
        agent();
        return;
    }
    // A test runner asks for the list first (`--list`, as cargo-nextest does; `--ignored`
    // for the ignored ones): the one test, named as libtest names it, and nothing is run.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--list") {
        if !args.iter().any(|a| a == "--ignored") {
            println!("a_sent_message_comes_back_streamed_to_the_page: test");
        }
        return;
    }
    a_sent_message_comes_back_streamed_to_the_page();
    println!("test a_sent_message_comes_back_streamed_to_the_page ... ok");
}

fn say(v: &Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{v}");
    let _ = out.flush();
}

/// The stand-in agent: ACP over stdio; a prompt is answered "echo: <text>" in four pieces,
/// but "hold" is answered only once it is cancelled (so messages wait behind it).
fn agent() {
    let mut held: Option<Value> = None;
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let Ok(m) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if m["method"] == "session/cancel" {
            if let Some(id) = held.take() {
                say(
                    &json!({ "jsonrpc": "2.0", "id": id, "result": { "stopReason": "cancelled" } }),
                );
            }
            continue;
        }
        let (Some(method), Some(id)) = (m["method"].as_str(), m.get("id").cloned()) else {
            continue;
        };
        let result = match method {
            "initialize" => json!({ "protocolVersion": 1, "agentCapabilities": {} }),
            "session/new" => json!({ "sessionId": "live-1" }),
            "session/prompt" => {
                let sid = m["params"]["sessionId"].clone();
                let text: String = m["params"]["prompt"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|p| p["text"].as_str())
                    .collect();
                if text == "hold" {
                    held = Some(id);
                    continue;
                }
                let answer: Vec<char> = format!("echo: {text}").chars().collect();
                for piece in answer.chunks(answer.len().div_ceil(4).max(1)) {
                    let s: String = piece.iter().collect();
                    say(
                        &json!({ "jsonrpc": "2.0", "method": "session/update", "params": {
                            "sessionId": sid,
                            "update": { "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": s } }
                        }}),
                    );
                }
                json!({ "stopReason": "end_turn" })
            }
            _ => {
                say(
                    &json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": "no" } }),
                );
                continue;
            }
        };
        say(&json!({ "jsonrpc": "2.0", "id": id, "result": result }));
    }
}

fn scratch() -> tempfile::TempDir {
    // Short: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix(MARK)
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::Builder::new().prefix(MARK).tempdir().unwrap();
}

/// The next envelope for the page, checked as the host's debug check would.
async fn post(rx: &mut mpsc::UnboundedReceiver<Envelope>) -> Envelope {
    let env = timeout(Duration::from_secs(60), rx.recv())
        .await
        .expect("the pane answered in time")
        .expect("the pane runs");
    assert!(check_host(&env).is_ok(), "{} {:?}", env.t, check_host(&env));
    env
}

fn a_sent_message_comes_back_streamed_to_the_page() {
    let dir = scratch();
    let home = dir.path().join("h");
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let me = std::env::current_exe().unwrap();
    let mut opts = HubOpts::new(Root::from_flag(&home), "fa-chat-live-test").may_start(true);
    opts.starter.program = Some(
        HubProgram::new(&me)
            .own_home()
            .env(ROLE, "hub")
            .env("FAUSTIAN_TEST_ACP", &me),
    );
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async move {
        let app = AppHub::open_with(opts).await.expect("the hub starts");
        let chat = app
            .start_chat("claude", &folder, None)
            .await
            .expect("agent.start")
            .chat;
        let (page_tx, page_rx) = mpsc::unbounded_channel();
        let (post_tx, mut post_rx) = mpsc::unbounded_channel();
        // A draft kept from before (an app that ended with half a message typed).
        let drafts = Drafts::under(&home);
        drafts.keep(&chat, "half a message").unwrap();
        let pane = tokio::spawn(run_keeping(
            app.clone(),
            chat.clone(),
            page_rx,
            post_tx,
            Some(drafts.clone()),
            None,
        ));

        // The page is ready: it gets the whole chat, the draft back in its box, and the most
        // characters a message may have (the hub's chat.draftMax, read with limits.list).
        page_tx.send(PageIn::Ready).unwrap();
        let (mut full, mut draft, mut limits) = (false, false, false);
        while !(full && draft && limits) {
            let env = post(&mut post_rx).await;
            let b = env.b.as_ref().unwrap();
            full |= env.t == "chat.update" && b["full"] == true;
            draft |= env.t == "chat.draft" && b["text"] == "half a message";
            limits |= env.t == "chat.limits" && b["draftMax"] == 100_000;
        }

        // v2's page sends; the answer streams back as partial updates.
        let send = Envelope::event(
            "chat.send",
            Some(json!({ "text": "hello pane", "attachments": [], "mode": "queue" })),
        );
        page_tx.send(PageIn::App(send)).unwrap();
        let mut ran = false;
        let mut seen: Vec<String> = Vec::new();
        let mut user = false;
        loop {
            let env = post(&mut post_rx).await;
            let b = env.b.unwrap();
            assert_eq!(b["full"], false, "deltas come as partial updates");
            for item in b["items"].as_array().unwrap() {
                match item["kind"].as_str() {
                    Some("user") => user |= item["text"] == "hello pane",
                    Some("agent") => {
                        let t = item["text"].as_str().unwrap().to_string();
                        if seen.last() != Some(&t) {
                            seen.push(t);
                        }
                    }
                    _ => {}
                }
            }
            match b["meta"]["state"].as_str() {
                Some("running") => ran = true,
                Some("idle") if ran => break,
                Some("failed") => panic!("the chat failed: {b}"),
                _ => {}
            }
        }
        assert!(user, "the sent message is drawn");
        assert_eq!(drafts.load(&chat), None, "sent: no longer a draft");
        assert_eq!(seen.last().map(String::as_str), Some("echo: hello pane"));
        assert!(seen.len() >= 2, "the answer came in pieces: {seen:?}");
        for w in seen.windows(2) {
            assert!(
                w[1].starts_with(&w[0]),
                "each piece adds to the last: {seen:?}"
            );
        }

        // The island is frozen and made again: the new page gets the whole chat in one full
        // update, the answer in it (that nothing goes to a gone page: fa-chat-pane's tests).
        page_tx.send(PageIn::Gone).unwrap();
        page_tx.send(PageIn::Ready).unwrap();
        let again = post(&mut post_rx).await.b.unwrap();
        assert_eq!(again["full"], true, "the new page gets the whole chat");
        let texts: Vec<&str> = again["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|i| i["text"].as_str())
            .collect();
        assert!(
            texts.contains(&"hello pane") && texts.contains(&"echo: hello pane"),
            "{texts:?}"
        );
        // …and the most characters a message may have, as the first page did.
        let limits = post(&mut post_rx).await;
        assert_eq!(limits.t, "chat.limits");
        assert_eq!(limits.b.unwrap()["draftMax"], 100_000);

        // The shell's "Devret": the page is told once to open its account menu.
        page_tx.send(PageIn::PickAccount).unwrap();
        let pick = post(&mut post_rx).await.b.unwrap();
        assert_eq!(pick["meta"]["pickAccount"], true, "{pick}");
        assert!(pick["meta"]["accounts"].is_array(), "{pick}");

        // A file row of the shell's right panel: the page is told once which card to show.
        let id = again["order"][0].as_str().unwrap().to_string();
        page_tx.send(PageIn::Reveal(id.clone())).unwrap();
        let shown = post(&mut post_rx).await.b.unwrap();
        assert_eq!(shown["meta"]["revealItem"], json!(id), "{shown}");

        // Files picked with the page's "+": the page is told each one's token (attach.added).
        let picked = folder.join("notes.pdf").display().to_string();
        page_tx.send(PageIn::Picked(vec![(picked, Ok(7))])).unwrap();
        let added = post(&mut post_rx).await;
        assert_eq!(added.t, "attach.added");
        assert_eq!(added.b.unwrap()["files"][0]["name"], "notes.pdf");

        // The clipboard's picture the host read for the page's clip.readFiles (Linux): the page
        // gets its token in the request's reply.
        let ask = Envelope::request("clip.readFiles", 7, Some(json!({})));
        page_tx
            .send(PageIn::Pasted(ask, Ok(Some(vec![0x89, b'P', b'N', b'G']))))
            .unwrap();
        let pasted = post(&mut post_rx).await;
        assert_eq!((pasted.re, pasted.ok), (Some(7), Some(true)), "{pasted:?}");
        assert_eq!(pasted.b.unwrap()["files"][0]["mime"], "image/png");

        // A message waiting behind a running turn, taken back with its ✕: it comes back for
        // the message box (chat.draft, before what is typed there).
        let send = |text: &str| {
            PageIn::App(Envelope::event(
                "chat.send",
                Some(json!({ "text": text, "attachments": [], "mode": "queue" })),
            ))
        };
        page_tx.send(send("hold")).unwrap();
        loop {
            let b = post(&mut post_rx).await.b.unwrap();
            if b["meta"]["state"] == "running" && b["meta"]["queued"] == json!([]) {
                break;
            }
        }
        // Messages sent one right after another wait in the order they were sent (each hub
        // call was its own task, and two of them could reach the hub the other way round).
        let burst = ["geri al", "iki", "üç", "dört", "beş", "altı"];
        for text in burst {
            page_tx.send(send(text)).unwrap();
        }
        let queued = loop {
            let b = post(&mut post_rx).await.b.unwrap();
            if b["meta"]["queued"]
                .as_array()
                .is_some_and(|q| q.len() == burst.len())
            {
                break b["meta"]["queued"].clone();
            }
        };
        assert_eq!(queued, json!(burst), "in the order sent");
        page_tx
            .send(PageIn::App(Envelope::event(
                "chat.unqueue",
                Some(json!({ "index": 0 })),
            )))
            .unwrap();
        let draft = loop {
            let env = post(&mut post_rx).await;
            if env.t == "chat.draft" {
                break env.b.unwrap();
            }
        };
        assert_eq!(draft, json!({ "text": "geri al", "prepend": true }));
        page_tx
            .send(PageIn::App(Envelope::event("chat.cancel", Some(json!({})))))
            .unwrap();

        drop(page_tx);
        let _ = timeout(Duration::from_secs(10), pane).await;

        // Where each chat's page was is kept while the chat is open only: N chats with a view
        // each, all closed, leave none (the app's `follow_views`, on the hub's list).
        let views = Views::default();
        let (said_tx, mut said_rx) = mpsc::unbounded_channel();
        let follow = tokio::spawn(follow_views(app.clone(), views.clone(), move |n| {
            let _ = said_tx.send(n);
        }));
        said_rx.recv().await.expect("it follows the list");
        let mut chats = vec![chat.clone()];
        for _ in 0..4 {
            let c = app.start_chat("claude", &folder, None).await.unwrap().chat;
            chats.push(c);
        }
        for c in &chats {
            views.keep(c, &json!({"anchor": "a", "offset": 0, "atBottom": false}));
        }
        assert_eq!(views.len(), chats.len());
        for c in &chats {
            app.hub()
                .call_raw("chat.close", json!({"chat": c, "stop": true}))
                .await
                .unwrap();
        }
        timeout(Duration::from_secs(30), async {
            while !views.is_empty() {
                said_rx.recv().await.expect("it follows the list");
            }
        })
        .await
        .expect("a closed chat's place goes");
        follow.abort();
        let hub = faustian_hub_life::hub_json::read(&Root::from_flag(&home).hub_json())
            .ok()
            .flatten()
            .map(|j| j.pid);
        let stop = app.hub().call_raw("hub.stop", json!({})).await.unwrap();
        assert_eq!(stop["stopping"], true);
        app.close().await;
        // The hub saves its chats as it stops (#226): it is gone before the folder is, or the
        // folder is left behind.
        if let Some(pid) = hub {
            let mut tick = tokio::time::interval(Duration::from_millis(50));
            let gone = timeout(Duration::from_secs(10), async {
                while faustian_hub_life::liveness::pid_alive(pid) {
                    tick.tick().await;
                }
            })
            .await;
            assert!(gone.is_ok(), "the hub {pid} did not end");
        }
    });
}
