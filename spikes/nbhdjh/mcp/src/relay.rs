//! `faustian-mcp stdio`: the thin relay a chat (or an outside client) runs as its MCP server.
//! It has no tool logic: it makes sure `serve` runs, then copies lines between stdio and serve.
//!
//! `--via=sock` (default) is the production relay: raw lines over `R/run/mcp.sock`.
//! `--via=http` and `--via=acp` exist for the oracle only: they let v2's unchanged stdio tests
//! reach the same `serve` over Streamable HTTP and over the MCP-over-ACP frames the hub would
//! send, so one `serve` is tested on all three transports. In production an HTTP agent POSTs to
//! serve itself and the ACP frames come from faustiand.

use crate::serve::run_dir;
use crate::tools::{error_null, ACP_VERSION};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpStream, UnixStream};
use tokio::sync::mpsc;

#[derive(Clone, Copy, PartialEq)]
pub enum Via {
    Sock,
    Http,
    Acp,
}

fn tokens() -> (String, String) {
    (
        std::env::var("FAUSTIAN_CHAT_TOKEN").unwrap_or_default(),
        std::env::var("FAUSTIAN_MCP_TOKEN").unwrap_or_default(),
    )
}

/// Connects to serve, starting it when it is not there (two relays may race: serve's lock lets
/// one through; the other exits and both relays connect to the winner).
async fn ensure_serve(root: &Path) -> std::io::Result<UnixStream> {
    let sock = run_dir(root).join("mcp.sock");
    if let Ok(s) = crate::hub::connect_unix(&sock).await {
        return Ok(s);
    }
    std::fs::create_dir_all(run_dir(root))?;
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(run_dir(root).join("mcp.log"))?;
    let exe = std::env::current_exe()?;
    std::process::Command::new(exe)
        .arg("serve")
        .env_remove("FAUSTIAN_CHAT_TOKEN")
        .env_remove("FAUSTIAN_MCP_TOKEN")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(log)
        .process_group(0)
        .spawn()?;
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        if let Ok(s) = crate::hub::connect_unix(&sock).await {
            return Ok(s);
        }
        if Instant::now() > until {
            return Err(std::io::Error::other("faustian-mcp serve did not start"));
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

pub async fn relay(root: PathBuf, via: Via) -> std::io::Result<()> {
    let stream = ensure_serve(&root).await?;
    match via {
        Via::Sock => relay_sock(stream).await,
        Via::Acp => relay_acp(stream).await,
        Via::Http => {
            drop(stream);
            relay_http(&root).await
        }
    }
}

async fn relay_sock(stream: UnixStream) -> std::io::Result<()> {
    let (chat, client) = tokens();
    let (mut r, mut w) = stream.into_split();
    let hello =
        json!({ "t": "hello", "transport": "stdio", "chatToken": chat, "mcpToken": client });
    w.write_all(format!("{hello}\n").as_bytes()).await?;
    let up = tokio::spawn(async move {
        let mut stdin = tokio::io::stdin();
        let _ = tokio::io::copy(&mut stdin, &mut w).await;
        let _ = w.shutdown().await;
    });
    let mut stdout = tokio::io::stdout();
    let _ = tokio::io::copy(&mut r, &mut stdout).await;
    let _ = stdout.flush().await;
    up.abort();
    Ok(())
}

fn stdout_writer() -> (mpsc::UnboundedSender<String>, tokio::task::JoinHandle<()>) {
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    let h = tokio::spawn(async move {
        let mut out = tokio::io::stdout();
        while let Some(s) = rx.recv().await {
            if out.write_all(s.as_bytes()).await.is_err() {
                break;
            }
            let _ = out.flush().await;
        }
    });
    (tx, h)
}

async fn relay_acp(stream: UnixStream) -> std::io::Result<()> {
    let (chat, client) = tokens();
    let (r, mut w) = stream.into_split();
    w.write_all(format!("{}\n", json!({ "t": "hello", "transport": "acp" })).as_bytes())
        .await?;
    let (out, writer) = stdout_writer();
    // frame id → (the JSON-RPC id, whether it was `initialize`)
    let waiting: Arc<Mutex<HashMap<u64, (Value, bool)>>> = Arc::new(Mutex::new(HashMap::new()));
    // The version the MCP binding speaks: what initialize settled on, else ACP's own.
    let version = Arc::new(Mutex::new(ACP_VERSION.to_string()));
    let (w2, v2, out2) = (waiting.clone(), version.clone(), out.clone());
    let down = tokio::spawn(async move {
        let mut reader = BufReader::new(r);
        let mut line = String::new();
        loop {
            line.clear();
            if reader.read_line(&mut line).await.unwrap_or(0) == 0 {
                break;
            }
            let Ok(f) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            let Some(fid) = f["id"].as_u64() else {
                continue;
            };
            let Some((id, init)) = w2.lock().unwrap().remove(&fid) else {
                continue;
            };
            let o = &f["outcome"];
            let msg = if o.get("error").is_some() {
                json!({ "jsonrpc": "2.0", "id": id, "error": o["error"] })
            } else {
                if init {
                    if let Some(v) = o["result"]["protocolVersion"].as_str() {
                        *v2.lock().unwrap() = v.to_string();
                    }
                }
                json!({ "jsonrpc": "2.0", "id": id, "result": o["result"] })
            };
            let _ = out2.send(format!("{msg}\n"));
        }
    });
    let mut stdin = BufReader::new(tokio::io::stdin());
    let mut line = String::new();
    let mut next: u64 = 1;
    loop {
        line.clear();
        if stdin.read_line(&mut line).await.unwrap_or(0) == 0 {
            break;
        }
        let text = line.trim();
        if text.is_empty() {
            continue;
        }
        // A broken message never becomes an envelope: the ACP connection's own JSON-RPC layer
        // answers it, as here.
        let msg = match serde_json::from_str::<Value>(text) {
            Ok(Value::Object(m)) => Value::Object(m),
            Ok(_) => {
                let _ = out.send(format!("{}\n", error_null(-32600, "Invalid request")));
                continue;
            }
            Err(_) => {
                let _ = out.send(format!("{}\n", error_null(-32700, "Parse error")));
                continue;
            }
        };
        let id = msg.get("id").cloned().unwrap_or(Value::Null);
        if id.is_null() {
            continue; // notifications have no outcome to carry
        }
        let mut params = msg.get("params").cloned().unwrap_or_else(|| json!({}));
        if !params.is_object() {
            params = json!({});
        }
        params["_meta"] = json!({
            "io.modelcontextprotocol/protocolVersion": version.lock().unwrap().clone(),
            "io.modelcontextprotocol/clientCapabilities": {},
        });
        let fid = next;
        next += 1;
        waiting
            .lock()
            .unwrap()
            .insert(fid, (id.clone(), msg["method"] == "initialize"));
        let frame = json!({
            "t": "acp", "id": fid, "chatToken": chat, "mcpToken": client,
            "envelope": { "serverId": "faustian", "requestId": id, "method": msg["method"], "params": params },
        });
        if w.write_all(format!("{frame}\n").as_bytes()).await.is_err() {
            break;
        }
    }
    let close = json!({ "t": "acp-close", "chatToken": chat, "mcpToken": client });
    let _ = w.write_all(format!("{close}\n").as_bytes()).await;
    let _ = w.shutdown().await;
    down.abort();
    drop(out);
    let _ = writer.await;
    Ok(())
}

/// A minimal HTTP/1.1 exchange on loopback: (status, session id header, body).
async fn http(
    port: u16,
    method: &str,
    headers: &[(&str, String)],
    body: &str,
) -> std::io::Result<(u16, Option<String>, String)> {
    let mut s = TcpStream::connect(("127.0.0.1", port)).await?;
    let mut req = format!("{method} /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n", body.len());
    for (k, v) in headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    req.push_str("\r\n");
    req.push_str(body);
    s.write_all(req.as_bytes()).await?;
    let mut raw = Vec::new();
    s.read_to_end(&mut raw).await?;
    let text = String::from_utf8_lossy(&raw);
    let (head, rest) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let status = head
        .split(' ')
        .nth(1)
        .and_then(|x| x.parse().ok())
        .unwrap_or(0);
    let sid = head.lines().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.eq_ignore_ascii_case("mcp-session-id")
            .then(|| v.trim().to_string())
    });
    Ok((status, sid, rest.to_string()))
}

async fn relay_http(root: &Path) -> std::io::Result<()> {
    let (chat, client) = tokens();
    let info: Value =
        serde_json::from_str(&std::fs::read_to_string(run_dir(root).join("mcp.json"))?)?;
    let port = info["port"].as_u64().unwrap_or(0) as u16;
    let (token, kind) = if chat.is_empty() {
        (client, "client")
    } else {
        (chat, "chat")
    };
    let base: Vec<(&str, String)> = if token.is_empty() {
        vec![]
    } else {
        vec![
            ("Authorization", format!("Bearer {token}")),
            ("Faustian-Token-Kind", kind.to_string()),
        ]
    };
    let base = Arc::new(base);
    // The session serve gave at initialize (only for a token the hub accepted), and the version
    // initialize settled on, sent on every request made outside a session.
    let state: Arc<Mutex<(Option<String>, Option<String>)>> = Arc::new(Mutex::new((None, None)));
    let (out, writer) = stdout_writer();
    let mut stdin = BufReader::new(tokio::io::stdin());
    let mut line = String::new();
    let mut inflight = tokio::task::JoinSet::new();
    loop {
        line.clear();
        if stdin.read_line(&mut line).await.unwrap_or(0) == 0 {
            break;
        }
        let text = line.trim().to_string();
        if text.is_empty() {
            continue;
        }
        let (base, state, out) = (base.clone(), state.clone(), out.clone());
        let init = serde_json::from_str::<Value>(&text)
            .map(|m| m["method"] == "initialize")
            .unwrap_or(false);
        let req = async move {
            for attempt in 0..2 {
                let mut h: Vec<(&str, String)> = base.to_vec();
                let (sid, proto) = state.lock().unwrap().clone();
                match (&sid, &proto) {
                    (Some(id), _) => h.push(("Mcp-Session-Id", id.clone())),
                    (None, Some(v)) => h.push(("MCP-Protocol-Version", v.clone())),
                    _ => {}
                }
                match http(port, "POST", &h, &text).await {
                    // serve dropped an idle session: go on without it
                    Ok((404, _, _)) if sid.is_some() && attempt == 0 => {
                        state.lock().unwrap().0 = None;
                        continue;
                    }
                    Ok((_, new_sid, body)) => {
                        if init {
                            let v = serde_json::from_str::<Value>(&body).ok();
                            let mut st = state.lock().unwrap();
                            st.0 = new_sid;
                            st.1 = v.and_then(|v| {
                                v["result"]["protocolVersion"].as_str().map(str::to_string)
                            });
                        }
                        if !body.trim().is_empty() {
                            let _ = out.send(format!("{}\n", body.trim()));
                        }
                    }
                    Err(e) => eprintln!("faustian-mcp stdio: {e}"),
                }
                break;
            }
        };
        // initialize first and alone, so the calls after it carry its session or version
        if init {
            req.await;
        } else {
            inflight.spawn(req);
        }
        while inflight.try_join_next().is_some() {}
    }
    inflight.abort_all();
    let sid = state.lock().unwrap().0.clone();
    if let Some(id) = sid {
        let mut h: Vec<(&str, String)> = base.to_vec();
        h.push(("Mcp-Session-Id", id));
        let _ = http(port, "DELETE", &h, "").await;
    }
    drop(out);
    let _ = writer.await;
    Ok(())
}
