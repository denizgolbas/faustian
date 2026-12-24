//! faustian-mcp (spike nbhdjh): one shared MCP server for every Faustian chat.
//!
//!   faustian-mcp serve [--port N] [--idle-ms N]   the one server (mcp.sock + loopback HTTP)
//!   faustian-mcp stdio [--via=sock|http|acp]      a chat's thin relay (FAUSTIAN_CHAT_TOKEN or
//!                                                 FAUSTIAN_MCP_TOKEN); starts serve when needed
//!
//! Data root: FAUSTIAN_HOME, else ~/.faustian (as v2: the hub's socket is R/remote/hub.sock).

mod hub;
mod relay;
mod serve;
mod tools;

use std::path::PathBuf;

const OPS: &str = include_str!("../ops.json");

fn root() -> PathBuf {
    if let Some(r) = std::env::var_os("FAUSTIAN_HOME") {
        return PathBuf::from(r);
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".faustian")
}

fn flag(args: &[String], name: &str) -> Option<String> {
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if let Some(v) = a.strip_prefix(&format!("--{name}=")) {
            return Some(v.to_string());
        }
        if a == &format!("--{name}") {
            return it.next().cloned();
        }
    }
    None
}

#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = match args.first().map(String::as_str) {
        Some("serve") => {
            let port = flag(&args, "port")
                .and_then(|p| p.parse().ok())
                .unwrap_or(0);
            let idle_ms = flag(&args, "idle-ms")
                .or_else(|| std::env::var("FAUSTIAN_MCP_IDLE_MS").ok())
                .and_then(|p| p.parse().ok())
                .unwrap_or(5000);
            serve::serve(
                serve::ServeOpts {
                    root: root(),
                    port,
                    idle_ms,
                },
                tools::Ops::parse(OPS),
            )
            .await
        }
        Some("stdio") | None => {
            let via = match flag(&args, "via").as_deref() {
                Some("http") => relay::Via::Http,
                Some("acp") => relay::Via::Acp,
                _ => relay::Via::Sock,
            };
            relay::relay(root(), via).await
        }
        Some(other) => {
            eprintln!("faustian-mcp: unknown command {other} (serve | stdio)");
            std::process::exit(2);
        }
    };
    if let Err(e) = r {
        eprintln!("faustian-mcp: {e}");
        std::process::exit(1);
    }
}
