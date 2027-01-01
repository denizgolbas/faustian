//! iroh endpoint plus a tick/echo probe that measures path selection and
//! the silence an application stream sees when the path changes.

use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use iroh::{
    Endpoint, EndpointId, SecretKey, TransportAddr, Watcher,
    endpoint::{Connection, PathEvent, QuicTransportConfig, presets},
};
use n0_future::StreamExt;
use serde::Serialize;
use sha2::{Digest, Sha256};
use tokio::sync::mpsc;

use crate::stats::{self, Echo, PathKind, Summary, Switch};

pub const ALPN: &[u8] = b"faustian/net-probe/0";
const FRAME: usize = 16;

/// Throwaway key derived from a seed, so CI jobs know each other's ids
/// in advance. Never use for anything real.
pub fn key_from_seed(seed: &str) -> SecretKey {
    let digest: [u8; 32] = Sha256::digest(seed.as_bytes()).into();
    SecretKey::from_bytes(&digest)
}

#[derive(Clone, Debug, Default)]
pub struct Opts {
    pub seed: Option<String>,
    /// Use only the relay (no UDP sockets at all).
    pub relay_only: bool,
    /// Per-path idle timeout (iroh default 15 s, its maximum). Keepalive on
    /// each path is set to a third of it. Lower = faster failover off a dead
    /// path, more keepalive traffic.
    pub path_idle: Option<Duration>,
}

pub async fn bind(opts: &Opts) -> Result<Endpoint> {
    let mut b = Endpoint::builder(presets::N0).alpns(vec![ALPN.to_vec()]);
    if let Some(seed) = &opts.seed {
        b = b.secret_key(key_from_seed(seed));
    }
    if opts.relay_only {
        b = b.clear_ip_transports();
    }
    if let Some(idle) = opts.path_idle {
        b = b.transport_config(
            QuicTransportConfig::builder()
                .default_path_max_idle_timeout(idle)
                .default_path_keep_alive_interval(idle / 3)
                .build(),
        );
    }
    Ok(b.bind().await?)
}

#[derive(Clone, Debug, Serialize)]
pub struct NetInfo {
    pub udp_v4: bool,
    pub udp_v6: bool,
    /// `Some(true)` means endpoint-dependent mapping ("hard"/symmetric NAT).
    pub mapping_varies_v4: Option<bool>,
    pub mapping_varies_v6: Option<bool>,
    pub preferred_relay: Option<String>,
    pub captive_portal: Option<bool>,
    pub direct_addrs: usize,
}

pub async fn net_info(ep: &Endpoint, wait: Duration) -> Option<NetInfo> {
    let mut w = ep.net_report();
    let deadline = Instant::now() + wait;
    loop {
        if let Some(r) = w.get() {
            return Some(NetInfo {
                udp_v4: r.udp_v4,
                udp_v6: r.udp_v6,
                mapping_varies_v4: r.mapping_varies_by_dest_ipv4,
                mapping_varies_v6: r.mapping_varies_by_dest_ipv6,
                preferred_relay: r.preferred_relay.as_ref().map(|u| u.to_string()),
                captive_portal: r.captive_portal,
                direct_addrs: ep.addr().ip_addrs().count(),
            });
        }
        let left = deadline.checked_duration_since(Instant::now())?;
        if tokio::time::timeout(left, w.updated()).await.is_err() {
            return None;
        }
    }
}

pub fn kind_of(addr: &TransportAddr) -> PathKind {
    match addr {
        TransportAddr::Relay(_) => PathKind::Relay,
        TransportAddr::Ip(a) if a.is_ipv4() => PathKind::DirectV4,
        TransportAddr::Ip(a) => match a.ip() {
            std::net::IpAddr::V6(v6) if v6.to_ipv4_mapped().is_some() => PathKind::DirectV4,
            _ => PathKind::DirectV6,
        },
        _ => PathKind::Other,
    }
}

fn selected_now(conn: &Connection) -> Option<PathKind> {
    conn.paths()
        .iter()
        .find(|p| p.is_selected())
        .map(|p| kind_of(p.remote_addr()))
}

/// Echo every bi stream on every incoming connection. Runs until `stop`.
pub async fn serve(ep: Endpoint, quiet: bool) -> Result<()> {
    while let Some(incoming) = ep.accept().await {
        tokio::spawn(async move {
            let conn = match incoming.await {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("accept failed: {e}");
                    return;
                }
            };
            let remote = conn.remote_id().fmt_short().to_string();
            if !quiet {
                eprintln!("conn from {remote}, path {:?}", selected_now(&conn));
                let mut ev = conn.path_events();
                let r2 = remote.clone();
                tokio::spawn(async move {
                    while let Some(e) = ev.next().await {
                        if let PathEvent::Selected { remote_addr, .. } = e {
                            eprintln!("{r2}: selected {:?}", kind_of(&remote_addr));
                        }
                    }
                });
            }
            while let Ok((mut send, mut recv)) = conn.accept_bi().await {
                tokio::spawn(async move {
                    let mut buf = [0u8; FRAME];
                    while recv.read_exact(&mut buf).await.is_ok() {
                        if send.write_all(&buf).await.is_err() {
                            break;
                        }
                    }
                });
            }
            if !quiet {
                eprintln!("conn from {remote} closed");
            }
        });
    }
    Ok(())
}

#[derive(Clone, Debug, Serialize)]
pub struct DialReport {
    pub label: String,
    pub relay_only: bool,
    pub online_ms: f64,
    pub connect_ms: Option<f64>,
    pub error: Option<String>,
    pub local: Option<NetInfo>,
    pub summary: Option<Summary>,
    /// Hooks that ran, with the time (ms since stream start) they started.
    pub hooks: Vec<HookRun>,
}

#[derive(Clone, Debug, Serialize)]
pub struct HookRun {
    pub t_ms: f64,
    pub cmd: String,
    pub ok: bool,
}

#[derive(Clone, Debug)]
pub struct DialOpts {
    pub label: String,
    pub target: EndpointId,
    pub secs: f64,
    pub tick_ms: u64,
    pub connect_timeout: Duration,
    /// Shell commands to run at `secs` after the stream starts (used to cut
    /// UDP or switch networks mid-stream). Empty on mobile.
    pub hooks: Vec<(f64, String)>,
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

/// Dial `target`, stream 16-byte ticks for `secs`, and summarize.
pub async fn dial(opts: &Opts, d: &DialOpts) -> DialReport {
    let t0 = Instant::now();
    let mut rep = DialReport {
        label: d.label.clone(),
        relay_only: opts.relay_only,
        online_ms: 0.0,
        connect_ms: None,
        error: None,
        local: None,
        summary: None,
        hooks: Vec::new(),
    };
    let ep = match bind(opts).await {
        Ok(ep) => ep,
        Err(e) => {
            rep.error = Some(format!("bind: {e:#}"));
            return rep;
        }
    };
    let _ = tokio::time::timeout(Duration::from_secs(10), ep.online()).await;
    rep.online_ms = ms(t0.elapsed());
    rep.local = net_info(&ep, Duration::from_secs(5)).await;
    match run_dial(&ep, d, &mut rep).await {
        Ok(()) => {}
        Err(e) => rep.error = Some(format!("{e:#}")),
    }
    ep.close().await;
    rep
}

async fn run_dial(ep: &Endpoint, d: &DialOpts, rep: &mut DialReport) -> Result<()> {
    let tc = Instant::now();
    let conn = tokio::time::timeout(d.connect_timeout, ep.connect(d.target, ALPN))
        .await
        .context("connect timed out")??;
    let start = Instant::now();
    rep.connect_ms = Some(ms(tc.elapsed()));

    // Path selections, timestamped relative to `start`.
    let (sw_tx, mut sw_rx) = mpsc::unbounded_channel::<Switch>();
    if let Some(k) = selected_now(&conn) {
        let _ = sw_tx.send(Switch { t_ms: 0.0, to: k });
    }
    let mut ev = conn.path_events();
    let sw_task = tokio::spawn(async move {
        while let Some(e) = ev.next().await {
            if let PathEvent::Selected { remote_addr, .. } = e {
                let _ = sw_tx.send(Switch {
                    t_ms: ms(start.elapsed()),
                    to: kind_of(&remote_addr),
                });
            }
        }
    });

    let hook_task = tokio::spawn(run_hooks(start, d.hooks.clone()));
    let (mut send, mut recv) = conn.open_bi().await?;
    let tick = Duration::from_millis(d.tick_ms);
    let total = Duration::from_secs_f64(d.secs);
    let writer = tokio::spawn(async move {
        let mut seq: u64 = 0;
        let mut iv = tokio::time::interval(tick);
        iv.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        while start.elapsed() < total {
            iv.tick().await;
            let mut f = [0u8; FRAME];
            f[..8].copy_from_slice(&seq.to_be_bytes());
            f[8..].copy_from_slice(&(start.elapsed().as_micros() as u64).to_be_bytes());
            if send.write_all(&f).await.is_err() {
                break;
            }
            seq += 1;
        }
        let _ = send.finish();
        seq
    });

    let mut echoes = Vec::new();
    let mut buf = [0u8; FRAME];
    // Drain for up to 5 s after the last tick.
    let hard_stop = total + Duration::from_secs(5);
    while let Some(left) = hard_stop.checked_sub(start.elapsed()) {
        match tokio::time::timeout(left, recv.read_exact(&mut buf)).await {
            Ok(Ok(_)) => {
                let now = start.elapsed();
                let sent_us = u64::from_be_bytes(buf[8..].try_into().expect("8 bytes"));
                echoes.push(Echo {
                    recv_ms: ms(now),
                    rtt_ms: (now.as_micros() as f64 - sent_us as f64) / 1000.0,
                });
            }
            _ => break,
        }
    }
    let sent = writer.await.unwrap_or(0);
    conn.close(0u32.into(), b"done");
    sw_task.abort();
    rep.hooks = hook_task.await.unwrap_or_default();
    let mut switches = Vec::new();
    while let Ok(s) = sw_rx.try_recv() {
        switches.push(s);
    }
    if echoes.is_empty() {
        bail!("no echo came back");
    }
    rep.summary = Some(stats::summarize(
        &switches,
        &echoes,
        d.tick_ms as f64,
        3.0 * d.tick_ms as f64,
        sent,
    ));
    Ok(())
}

async fn run_hooks(start: Instant, mut hooks: Vec<(f64, String)>) -> Vec<HookRun> {
    hooks.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = Vec::new();
    for (at, cmd) in hooks {
        let due = Duration::from_secs_f64(at);
        if let Some(wait) = due.checked_sub(start.elapsed()) {
            tokio::time::sleep(wait).await;
        }
        let t_ms = ms(start.elapsed());
        let ok = tokio::process::Command::new("sh")
            .arg("-c")
            .arg(&cmd)
            .status()
            .await
            .is_ok_and(|s| s.success());
        out.push(HookRun { t_ms, cmd, ok });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_key_is_stable() {
        let a = key_from_seed("x").public();
        let b = key_from_seed("x").public();
        let c = key_from_seed("y").public();
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn kinds() {
        let v4: std::net::SocketAddr = "1.2.3.4:5".parse().unwrap();
        let mapped: std::net::SocketAddr = "[::ffff:1.2.3.4]:5".parse().unwrap();
        let v6: std::net::SocketAddr = "[2001:db8::1]:5".parse().unwrap();
        assert_eq!(kind_of(&TransportAddr::Ip(v4)), PathKind::DirectV4);
        assert_eq!(kind_of(&TransportAddr::Ip(mapped)), PathKind::DirectV4);
        assert_eq!(kind_of(&TransportAddr::Ip(v6)), PathKind::DirectV6);
    }

    /// Two endpoints in one process, no relay, no internet: stream must flow
    /// over a direct path. Guards the probe logic itself.
    #[tokio::test(flavor = "multi_thread")]
    async fn local_pair_direct() -> Result<()> {
        // On the loopback only, with no gateway probing: nothing listens on the machine's
        // network, so macOS's firewall asks no question (orm6oj: with the default `0.0.0.0`
        // bind and the portmapper, its question came to the front on a runner).
        let local = || -> Result<_> {
            Ok(Endpoint::builder(presets::Minimal)
                .clear_ip_transports()
                .bind_addr("127.0.0.1:0")?
                .portmapper_config(iroh::endpoint::PortmapperConfig::Disabled))
        };
        let server = local()?.alpns(vec![ALPN.to_vec()]).bind().await?;
        let addr = server.addr();
        tokio::spawn(serve(server.clone(), true));
        let client = local()?.bind().await?;
        let conn = client.connect(addr, ALPN).await?;
        let (mut s, mut r) = conn.open_bi().await?;
        s.write_all(&[7u8; FRAME]).await?;
        let mut buf = [0u8; FRAME];
        r.read_exact(&mut buf).await?;
        assert_eq!(buf, [7u8; FRAME]);
        assert!(selected_now(&conn).is_some_and(|k| k.is_direct()));
        client.close().await;
        server.close().await;
        Ok(())
    }
}
