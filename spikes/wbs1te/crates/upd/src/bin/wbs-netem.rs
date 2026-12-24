//! `wbs-netem` — a small HTTP `CONNECT` proxy that makes a bad link without `sudo`.
//!
//! The acceptance text names `tc`/`pfctl`. Those need root and would throttle the whole machine,
//! which other people are using. This proxy does the same to one client only:
//!
//! ```text
//! wbs-netem --port-file <f> --stats <f>
//!           [--rate-bps N]                    cap on bytes/s towards the client (125000 = 1 Mbit/s)
//!           [--cut-at BYTES --cut-secs S]     at BYTES: close every connection, refuse new ones for S s
//!           [--stall-at BYTES --stall-secs S] at BYTES: keep connections open but pass nothing for S s
//! ```
//! `--stats` is rewritten every 200 ms with the bytes that went towards the client.

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    Pass,
    Cut,
    Stall,
}

struct Ctl {
    t0: Instant,
    down: AtomicU64,
    up: AtomicU64,
    rate: Option<f64>,
    bucket: Mutex<(f64, Instant)>,
    state: watch::Sender<State>,
    cut: Option<(u64, f64)>,
    stall: Option<(u64, f64)>,
    cut_fired: AtomicBool,
    stall_fired: AtomicBool,
}

impl Ctl {
    fn log(&self, what: &str) {
        println!(
            "{}",
            serde_json::json!({"t_ms": self.t0.elapsed().as_millis() as u64, "netem": what, "down": self.down.load(Relaxed)})
        );
    }

    /// The largest write that keeps the flow smooth: 50 ms of the rate.
    fn burst(&self) -> usize {
        self.rate
            .map_or(16 * 1024, |r| ((r * 0.05) as usize).clamp(1024, 16 * 1024))
    }

    /// Wait until `n` bytes may pass.
    async fn take(&self, n: usize) {
        let Some(rate) = self.rate else { return };
        loop {
            let wait = {
                let mut b = self.bucket.lock().unwrap();
                let now = Instant::now();
                b.0 = (b.0 + now.duration_since(b.1).as_secs_f64() * rate).min(self.burst() as f64);
                b.1 = now;
                if b.0 >= n as f64 {
                    b.0 -= n as f64;
                    return;
                }
                (n as f64 - b.0) / rate
            };
            tokio::time::sleep(Duration::from_secs_f64(wait)).await;
        }
    }

    fn trigger(self: &Arc<Self>) {
        let down = self.down.load(Relaxed);
        for (rule, fired, state, name) in [
            (self.cut, &self.cut_fired, State::Cut, "cut"),
            (self.stall, &self.stall_fired, State::Stall, "stall"),
        ] {
            if let Some((at, secs)) = rule
                && down >= at
                && !fired.swap(true, Relaxed)
            {
                self.state.send_replace(state);
                self.log(&format!("{name}-start"));
                let me = self.clone();
                let name = name.to_string();
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_secs_f64(secs)).await;
                    me.state.send_replace(State::Pass);
                    me.log(&format!("{name}-end"));
                });
            }
        }
    }
}

async fn serve(mut client: TcpStream, ctl: Arc<Ctl>) -> std::io::Result<()> {
    let mut state = ctl.state.subscribe();
    if *state.borrow() == State::Cut {
        return Ok(()); // dropped: the client sees the link is gone
    }
    // Read the CONNECT head.
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        if client.read(&mut byte).await? == 0 || head.len() > 8192 {
            return Ok(());
        }
        head.push(byte[0]);
    }
    let head = String::from_utf8_lossy(&head).into_owned();
    let mut parts = head.split_whitespace();
    let (Some("CONNECT"), Some(target)) = (parts.next(), parts.next()) else {
        client.write_all(b"HTTP/1.1 405 Method Not Allowed\r\n\r\n").await?;
        return Ok(());
    };
    while *state.borrow() == State::Stall {
        let _ = state.changed().await;
    }
    let server = TcpStream::connect(target).await?;
    client.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n").await?;
    let (mut cr, mut cw) = client.into_split();
    let (mut sr, mut sw) = server.into_split();

    let up_ctl = ctl.clone();
    let up = async move {
        let mut buf = vec![0u8; 16 * 1024];
        loop {
            let n = cr.read(&mut buf).await?;
            if n == 0 {
                return sw.shutdown().await;
            }
            sw.write_all(&buf[..n]).await?;
            up_ctl.up.fetch_add(n as u64, Relaxed);
        }
    };
    let down_ctl = ctl.clone();
    let mut down_state = ctl.state.subscribe();
    let down = async move {
        let mut buf = vec![0u8; 16 * 1024];
        loop {
            while *down_state.borrow() == State::Stall {
                let _ = down_state.changed().await; // hold the bytes; the socket stays open
            }
            let cap = down_ctl.burst();
            let n = sr.read(&mut buf[..cap]).await?;
            if n == 0 {
                return cw.shutdown().await;
            }
            down_ctl.take(n).await;
            cw.write_all(&buf[..n]).await?;
            down_ctl.down.fetch_add(n as u64, Relaxed);
            down_ctl.trigger();
        }
    };
    let cut = async {
        loop {
            if *state.borrow() == State::Cut {
                return;
            }
            if state.changed().await.is_err() {
                return;
            }
        }
    };
    tokio::select! {
        r = async { tokio::try_join!(up, down) } => r.map(|_| ()),
        () = cut => Ok(()), // both halves are dropped here
    }
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn pair(args: &[String], at: &str, secs: &str) -> Option<(u64, f64)> {
    Some((
        arg(args, at)?.parse().expect("bytes"),
        arg(args, secs)?.parse().expect("seconds"),
    ))
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let ctl = Arc::new(Ctl {
        t0: Instant::now(),
        down: AtomicU64::new(0),
        up: AtomicU64::new(0),
        rate: arg(&args, "--rate-bps").map(|v| v.parse().expect("--rate-bps")),
        bucket: Mutex::new((0.0, Instant::now())),
        state: watch::channel(State::Pass).0,
        cut: pair(&args, "--cut-at", "--cut-secs"),
        stall: pair(&args, "--stall-at", "--stall-secs"),
        cut_fired: AtomicBool::new(false),
        stall_fired: AtomicBool::new(false),
    });
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();
    if let Some(f) = arg(&args, "--port-file") {
        std::fs::write(f, port.to_string())?;
    }
    ctl.log(&format!("listening on 127.0.0.1:{port}"));
    if let Some(f) = arg(&args, "--stats") {
        let ctl = ctl.clone();
        tokio::spawn(async move {
            loop {
                let v = serde_json::json!({"down": ctl.down.load(Relaxed), "up": ctl.up.load(Relaxed),
                    "t_ms": ctl.t0.elapsed().as_millis() as u64});
                let _ = std::fs::write(&f, v.to_string());
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
        });
    }
    loop {
        let (sock, _) = listener.accept().await?;
        let ctl = ctl.clone();
        tokio::spawn(async move {
            let _ = serve(sock, ctl).await;
        });
    }
}
