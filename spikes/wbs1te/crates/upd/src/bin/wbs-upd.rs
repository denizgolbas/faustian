//! `wbs-upd` — the REL-0.4 bench driver.
//!
//! ```text
//! wbs-upd keygen <dir>                         root.key (secret) and root.pub, hex
//! wbs-upd mkfeed <version> <url> <size> <sha256> <feed.json>
//! wbs-upd sign <feed.json> <root.key>          writes <feed.json>.sig
//! wbs-upd fetch --feed <feed.json> --pubkey <root.pub> --out <dir>
//!               [--proxy http://127.0.0.1:PORT] [--stall-secs N] [--max-retries N]
//! ```
//! `fetch` prints JSONL: one object per event, each with `t_ms` since the process started.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use wbs_upd::download::{Event, Job, Options, download};
use wbs_upd::{UpdateError, feed};

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn need(args: &[String], name: &str) -> Result<String, UpdateError> {
    arg(args, name).ok_or_else(|| UpdateError::Other(format!("missing {name}")))
}

fn line(t0: Instant, mut v: serde_json::Value) {
    v["t_ms"] = serde_json::json!(t0.elapsed().as_millis() as u64);
    println!("{v}");
}

async fn fetch(args: &[String], t0: Instant) -> Result<PathBuf, UpdateError> {
    let feed_path = need(args, "--feed")?;
    let pubkey = std::fs::read_to_string(need(args, "--pubkey")?)?;
    let out = PathBuf::from(need(args, "--out")?);
    let bytes = std::fs::read(&feed_path)?;
    let sig = std::fs::read_to_string(format!("{feed_path}.sig"))?;
    // Signature first. On failure nothing below runs, so no request leaves the machine.
    let f = feed::verify(&bytes, &sig, &pubkey)?;
    line(
        t0,
        serde_json::json!({"event": "feed-ok", "version": f.version, "size": f.artifact.size}),
    );

    let mut opts = Options {
        proxy: arg(args, "--proxy"),
        ..Options::default()
    };
    if let Some(s) = arg(args, "--stall-secs") {
        opts.stall = Duration::from_secs_f64(s.parse().map_err(|_| UpdateError::Other("--stall-secs".into()))?);
    }
    if let Some(s) = arg(args, "--max-retries") {
        opts.max_retries = s.parse().map_err(|_| UpdateError::Other("--max-retries".into()))?;
    }
    let name = f.artifact.url.rsplit('/').next().unwrap_or("artifact").to_string();
    let job = Job {
        url: f.artifact.url,
        size: f.artifact.size,
        sha256: f.artifact.sha256,
        dest: out.join(name),
    };
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Event>();
    let printer = tokio::spawn(async move {
        while let Some(e) = rx.recv().await {
            line(t0, serde_json::to_value(&e).expect("events serialize"));
        }
    });
    let res = download(job, opts, tx).await;
    let _ = printer.await;
    res
}

fn tool(args: &[String]) -> Result<(), UpdateError> {
    let s: Vec<&str> = args.iter().map(String::as_str).collect();
    match s.as_slice() {
        ["keygen", dir] => {
            let (sk, pk) = feed::keygen();
            std::fs::create_dir_all(dir)?;
            std::fs::write(Path::new(dir).join("root.key"), sk)?;
            std::fs::write(Path::new(dir).join("root.pub"), pk)?;
        }
        ["mkfeed", version, url, size, sha256, out] => {
            let f = feed::Feed {
                version: version.to_string(),
                generated: "2026-12-24T00:00:00Z".into(),
                artifact: feed::Artifact {
                    url: url.to_string(),
                    size: size.parse().map_err(|_| UpdateError::Other("size".into()))?,
                    sha256: sha256.to_string(),
                },
            };
            std::fs::write(
                out,
                serde_json::to_vec_pretty(&f).map_err(|e| UpdateError::Other(e.to_string()))?,
            )?;
        }
        ["sign", feed_path, key] => {
            let sig = feed::sign(&std::fs::read(feed_path)?, &std::fs::read_to_string(key)?)?;
            std::fs::write(format!("{feed_path}.sig"), sig)?;
        }
        _ => {
            return Err(UpdateError::Other(
                "usage: wbs-upd keygen|mkfeed|sign|fetch … (see the file header)".into(),
            ));
        }
    }
    Ok(())
}

#[tokio::main]
async fn main() -> ExitCode {
    let t0 = Instant::now();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let res = if args.first().map(String::as_str) == Some("fetch") {
        fetch(&args, t0)
            .await
            .map(|p| line(t0, serde_json::json!({"event": "done", "path": p})))
    } else {
        tool(&args)
    };
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            line(
                t0,
                serde_json::json!({"event": "failed", "code": e.code(), "detail": e.to_string()}),
            );
            ExitCode::from(if matches!(e, UpdateError::BadSignature(_)) {
                3
            } else {
                1
            })
        }
    }
}
