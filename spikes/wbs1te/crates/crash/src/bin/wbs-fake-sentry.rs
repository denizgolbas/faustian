//! `wbs-fake-sentry <out-dir> -- <command> [args…]` — a local stand-in for Sentry's envelope
//! endpoint, for the REL-0.6 check. No network beyond 127.0.0.1.
//!
//! 1. Binds 127.0.0.1 on a free port and prints `ready <dsn>`.
//! 2. Runs `<command>`, with every `{dsn}` in its arguments replaced by that DSN.
//! 3. Each `POST /api/1/envelope/` that carries the DSN's key in `X-Sentry-Auth` is saved as
//!    `<out-dir>/envelope-<n>.bin` *before* the 200 answer goes out, so once the command has
//!    exited every envelope it sent is on disk. Anything else gets a 4xx and is counted.
//! 4. When the command exits, prints `received <n> envelope(s), refused <m>` and exits with the
//!    command's code (1 if a request was refused).
//!
//! The order comes from events (bind before spawn, file before answer, wait for the child), not
//! from sleeps.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

use anyhow::{Context, Result, bail};

const KEY: &str = "fakekey";
const PROJECT: &str = "1";

struct State {
    out: PathBuf,
    received: AtomicUsize,
    refused: AtomicUsize,
}

fn answer(stream: &mut TcpStream, status: &str, body: &str) -> std::io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )?;
    stream.flush()
}

fn serve(mut stream: TcpStream, state: &State) -> Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request = String::new();
    reader.read_line(&mut request)?;
    let mut length = None;
    let mut auth = String::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || line == "\r\n" {
            break;
        }
        let (name, value) = line.split_once(':').unwrap_or((&line, ""));
        match name.trim().to_ascii_lowercase().as_str() {
            "content-length" => length = value.trim().parse::<usize>().ok(),
            "x-sentry-auth" => auth = value.trim().to_string(),
            _ => {}
        }
    }
    let path_ok = request.split_whitespace().nth(1) == Some(&format!("/api/{PROJECT}/envelope/"));
    let auth_ok = auth.starts_with("Sentry ") && auth.contains(&format!("sentry_key={KEY}"));
    if !request.starts_with("POST ") || !path_ok || !auth_ok {
        state.refused.fetch_add(1, SeqCst);
        return Ok(answer(&mut stream, "403 Forbidden", r#"{"detail":"bad path or key"}"#)?);
    }
    let Some(length) = length else {
        state.refused.fetch_add(1, SeqCst);
        return Ok(answer(&mut stream, "411 Length Required", "{}")?);
    };
    let mut body = vec![0u8; length];
    reader.read_exact(&mut body)?;
    let (header, _) = wbs_crash::envelope::parse(&body).context("not an envelope")?;
    let id = header["event_id"].as_str().unwrap_or_default().to_string();
    let n = state.received.fetch_add(1, SeqCst) + 1;
    let file = state.out.join(format!("envelope-{n}.bin"));
    let tmp = file.with_extension("part");
    std::fs::write(&tmp, &body)?;
    std::fs::rename(&tmp, &file)?;
    answer(&mut stream, "200 OK", &serde_json::json!({ "id": id }).to_string())?;
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let usage = "usage: wbs-fake-sentry <out-dir> -- <command> [args…]";
    let out = PathBuf::from(args.first().context(usage)?);
    if args.get(1).map(String::as_str) != Some("--") || args.len() < 3 {
        bail!("{usage}");
    }
    std::fs::create_dir_all(&out)?;
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let dsn = format!("http://{KEY}@{}/{PROJECT}", listener.local_addr()?);
    println!("ready {dsn}");

    let state = Arc::new(State {
        out: out.clone(),
        received: AtomicUsize::new(0),
        refused: AtomicUsize::new(0),
    });
    let serving = state.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            if let Err(e) = serve(stream, &serving) {
                serving.refused.fetch_add(1, SeqCst);
                eprintln!("wbs-fake-sentry: {e:#}");
            }
        }
    });

    let cmd: Vec<String> = args[2..].iter().map(|a| a.replace("{dsn}", &dsn)).collect();
    let status = std::process::Command::new(&cmd[0])
        .args(&cmd[1..])
        .status()
        .with_context(|| format!("run {}", cmd[0]))?;
    let (received, refused) = (state.received.load(SeqCst), state.refused.load(SeqCst));
    println!("received {received} envelope(s), refused {refused}");
    write_count(&out, received)?;
    if refused > 0 {
        std::process::exit(1);
    }
    std::process::exit(status.code().unwrap_or(1));
}

/// `<out-dir>/received` holds the count, for a script that checks "nothing was sent".
fn write_count(out: &Path, n: usize) -> Result<()> {
    Ok(std::fs::write(out.join("received"), n.to_string())?)
}
