//! `faustian-net` probe CLI (S17 spike).
//!
//!   faustian-net id     --seed S
//!   faustian-net listen [--seed S] [--secs N] [--relay-only] [--path-idle-ms N]
//!   faustian-net dial   <ENDPOINT_ID | seed:S> [--label L] [--secs N] [--tick-ms N]
//!                       [--relay-only] [--path-idle-ms N] [--seed S] [--retry-secs N]
//!                       [--at SECS=CMD]...
//!
//! `dial` prints one JSON line (the report) on stdout. `--retry-secs` keeps
//! re-dialing while the peer is not reachable yet (CI jobs start at slightly
//! different times). `--at 10=CMD` runs `sh -c CMD` 10 s after the stream
//! starts, e.g. to cut UDP mid-stream.

use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use faustian_net::probe::{self, DialOpts, Opts};

struct Args {
    cmd: String,
    pos: Vec<String>,
    seed: Option<String>,
    label: Option<String>,
    secs: Option<f64>,
    tick_ms: u64,
    relay_only: bool,
    path_idle_ms: Option<u64>,
    retry_secs: f64,
    hooks: Vec<(f64, String)>,
}

fn parse() -> Result<Args> {
    let mut it = std::env::args().skip(1);
    let cmd = it
        .next()
        .context("usage: faustian-net id|listen|dial ...")?;
    let mut a = Args {
        cmd,
        pos: vec![],
        seed: None,
        label: None,
        secs: None,
        tick_ms: 10,
        relay_only: false,
        path_idle_ms: None,
        retry_secs: 0.0,
        hooks: vec![],
    };
    while let Some(x) = it.next() {
        match x.as_str() {
            "--seed" => a.seed = Some(it.next().context("--seed value")?),
            "--label" => a.label = Some(it.next().context("--label value")?),
            "--secs" => a.secs = Some(it.next().context("--secs value")?.parse()?),
            "--tick-ms" => a.tick_ms = it.next().context("--tick-ms value")?.parse()?,
            "--retry-secs" => a.retry_secs = it.next().context("--retry-secs value")?.parse()?,
            "--at" => {
                let v = it.next().context("--at SECS=CMD")?;
                let (t, c) = v.split_once('=').context("--at SECS=CMD")?;
                a.hooks.push((t.parse()?, c.to_string()));
            }
            "--relay-only" => a.relay_only = true,
            "--path-idle-ms" => {
                a.path_idle_ms = Some(it.next().context("--path-idle-ms value")?.parse()?)
            }
            s if s.starts_with("--") => bail!("unknown flag {s}"),
            _ => a.pos.push(x),
        }
    }
    Ok(a)
}

#[tokio::main]
async fn main() -> Result<()> {
    let a = parse()?;
    let opts = Opts {
        seed: a.seed.clone(),
        relay_only: a.relay_only,
        path_idle: a.path_idle_ms.map(Duration::from_millis),
    };
    match a.cmd.as_str() {
        "id" => {
            let seed = a.seed.context("--seed required")?;
            println!("{}", probe::key_from_seed(&seed).public());
        }
        "listen" => {
            let ep = probe::bind(&opts).await?;
            let _ = tokio::time::timeout(Duration::from_secs(10), ep.online()).await;
            println!("{}", ep.id());
            let info = probe::net_info(&ep, Duration::from_secs(5)).await;
            eprintln!("net: {}", serde_json::to_string(&info)?);
            let serve = probe::serve(ep.clone(), false);
            match a.secs {
                Some(s) => {
                    let _ = tokio::time::timeout(Duration::from_secs_f64(s), serve).await;
                }
                None => serve.await?,
            }
            ep.close().await;
        }
        "dial" => {
            let raw = a.pos.first().context("endpoint id or seed:S")?;
            let target = match raw.strip_prefix("seed:") {
                Some(s) => probe::key_from_seed(s).public(),
                None => raw.parse()?,
            };
            let d = DialOpts {
                label: a.label.unwrap_or_else(|| "dial".into()),
                target,
                secs: a.secs.unwrap_or(20.0),
                tick_ms: a.tick_ms,
                connect_timeout: Duration::from_secs(30),
                hooks: a.hooks,
            };
            let t0 = Instant::now();
            let mut attempts = 0u32;
            let rep = loop {
                attempts += 1;
                let rep = probe::dial(&opts, &d).await;
                let unreachable = rep.connect_ms.is_none() && rep.error.is_some();
                if !unreachable || t0.elapsed().as_secs_f64() >= a.retry_secs {
                    break rep;
                }
                tokio::time::sleep(Duration::from_secs(5)).await;
            };
            let mut v = serde_json::to_value(&rep)?;
            v["attempts"] = attempts.into();
            println!("{}", serde_json::to_string(&v)?);
        }
        c => bail!("unknown command {c}"),
    }
    Ok(())
}
