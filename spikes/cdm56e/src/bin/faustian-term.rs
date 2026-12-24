//! Spike `faustian-term`: one process that owns every PTY.
//!
//! usage: faustian-term <socket> [--orphan-secs N]
//!
//! Clients (in the product: only faustiand) connect over a local socket. When
//! the last client goes away, terminals keep running and keep buffering for
//! `--orphan-secs` (default 1800); a new client re-attaches and gets a screen
//! snapshot, then live output.

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use faustian_term_spike::{Conn, Ev, Req, Screen, TermInfo, b64, sock_name, unb64};
use interprocess::local_socket::{ListenerOptions, prelude::*};
use portable_pty::{ChildKiller, CommandBuilder, MasterPty, PtySize, native_pty_system};

const RING_BYTES: usize = 8 * 1024 * 1024;

struct Inner {
    screen: Screen,
    ring: VecDeque<u8>,
    /// Total PTY output bytes since the terminal started.
    at: u64,
    subs: Vec<(u64, Sender<Ev>)>,
    exit: Option<u32>,
}

struct TermState {
    id: String,
    inner: Mutex<Inner>,
    writer: Mutex<Box<dyn Write + Send>>,
    master: Mutex<Box<dyn MasterPty + Send>>,
    killer: Mutex<Box<dyn ChildKiller + Send + Sync>>,
}

impl TermState {
    fn broadcast(inner: &mut Inner, ev: Ev) {
        inner.subs.retain(|(_, s)| s.send(ev.clone()).is_ok());
    }
}

struct Server {
    terms: Mutex<HashMap<String, Arc<TermState>>>,
    next: AtomicU64,
    next_conn: AtomicU64,
    clients: AtomicUsize,
    last_client_gone: Mutex<Option<Instant>>,
}

fn log(msg: &str) {
    eprintln!("[faustian-term {}] {msg}", std::process::id());
}

fn open(srv: &Arc<Server>, req: Req) -> anyhow::Result<Ev> {
    let Req::Open {
        cmd,
        args,
        env,
        cwd,
        cols,
        rows,
    } = req
    else {
        unreachable!()
    };
    let pair = native_pty_system().openpty(PtySize {
        rows,
        cols,
        pixel_width: 0,
        pixel_height: 0,
    })?;
    let mut cb = CommandBuilder::new(&cmd);
    cb.args(&args);
    // Faustian's own variables are never inherited into user terminals.
    for (k, _) in std::env::vars() {
        if k.starts_with("FAUSTIAN_") {
            cb.env_remove(k);
        }
    }
    for (k, v) in env {
        cb.env(k, v);
    }
    if let Some(c) = cwd {
        cb.cwd(c);
    }
    let mut child = pair.slave.spawn_command(cb)?;
    drop(pair.slave);
    let pid = child.process_id();
    let reader = pair.master.try_clone_reader()?;
    let writer = pair.master.take_writer()?;
    let id = format!("t{}", srv.next.fetch_add(1, Ordering::SeqCst));
    let ts = Arc::new(TermState {
        id: id.clone(),
        inner: Mutex::new(Inner {
            screen: Screen::new(cols, rows),
            ring: VecDeque::new(),
            at: 0,
            subs: Vec::new(),
            exit: None,
        }),
        writer: Mutex::new(writer),
        master: Mutex::new(pair.master),
        killer: Mutex::new(child.clone_killer()),
    });
    srv.terms.lock().unwrap().insert(id.clone(), ts.clone());

    let reader_done = Arc::new(AtomicU64::new(0));
    {
        let ts = ts.clone();
        let done = reader_done.clone();
        thread::spawn(move || pump(ts, reader, done));
    }
    {
        let ts = ts.clone();
        thread::spawn(move || {
            let code = child.wait().map(|s| s.exit_code()).unwrap_or(255);
            // Unix: wait for the reader to drain to EOF. Windows ConPTY does
            // not give EOF while the master is open, so give it a short grace.
            let t0 = Instant::now();
            while reader_done.load(Ordering::SeqCst) == 0 && t0.elapsed() < Duration::from_secs(2) {
                thread::sleep(Duration::from_millis(20));
            }
            let mut g = ts.inner.lock().unwrap();
            g.exit = Some(code);
            let ev = Ev::Exit {
                term: ts.id.clone(),
                code,
            };
            TermState::broadcast(&mut g, ev);
            log(&format!("{} exited with {code}", ts.id));
        });
    }
    log(&format!("opened {id} pid={pid:?} cmd={cmd}"));
    Ok(Ev::Opened { term: id, pid })
}

fn pump(ts: Arc<TermState>, mut reader: Box<dyn Read + Send>, done: Arc<AtomicU64>) {
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = match reader.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        let bytes = &buf[..n];
        let mut g = ts.inner.lock().unwrap();
        let reply = g.screen.feed(bytes);
        if !reply.is_empty() {
            // Spike: the sidecar always answers. Product: only when no rw viewer
            // is attached, or the viewer's emulator answers too (double replies).
            let mut w = ts.writer.lock().unwrap();
            let _ = w.write_all(&reply);
            let _ = w.flush();
        }
        g.ring.extend(bytes);
        let over = g.ring.len().saturating_sub(RING_BYTES);
        g.ring.drain(..over);
        let at = g.at;
        g.at += n as u64;
        let ev = Ev::Out {
            term: ts.id.clone(),
            at,
            data: b64(bytes),
        };
        TermState::broadcast(&mut g, ev);
    }
    done.store(1, Ordering::SeqCst);
}

fn find(srv: &Server, id: &str) -> anyhow::Result<Arc<TermState>> {
    srv.terms
        .lock()
        .unwrap()
        .get(id)
        .cloned()
        .ok_or_else(|| anyhow::anyhow!("no terminal {id}"))
}

fn handle(
    srv: &Arc<Server>,
    req: Req,
    out: &Sender<Ev>,
    conn_id: u64,
) -> anyhow::Result<Option<Ev>> {
    Ok(Some(match req {
        r @ Req::Open { .. } => open(srv, r)?,
        Req::Attach { term } => {
            let ts = find(srv, &term)?;
            // Snapshot and subscribe under one lock: no gap, no duplicate.
            let mut g = ts.inner.lock().unwrap();
            let (rows, cursor) = g.screen.snapshot();
            out.send(Ev::Snapshot {
                term,
                at: g.at,
                rows,
                cursor,
                exit: g.exit,
            })?;
            g.subs.push((conn_id, out.clone()));
            return Ok(None);
        }
        Req::Write { term, data } => {
            let ts = find(srv, &term)?;
            let mut w = ts.writer.lock().unwrap();
            w.write_all(&unb64(&data))?;
            w.flush()?;
            Ev::Ok
        }
        Req::Resize { term, cols, rows } => {
            let ts = find(srv, &term)?;
            ts.master.lock().unwrap().resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })?;
            ts.inner.lock().unwrap().screen.resize(cols, rows);
            Ev::Ok
        }
        Req::List => {
            let terms = srv
                .terms
                .lock()
                .unwrap()
                .values()
                .map(|t| {
                    let g = t.inner.lock().unwrap();
                    TermInfo {
                        term: t.id.clone(),
                        at: g.at,
                        exit: g.exit,
                    }
                })
                .collect();
            Ev::List { terms }
        }
        Req::Close { term } => {
            let ts = find(srv, &term)?;
            let _ = ts.killer.lock().unwrap().kill();
            srv.terms.lock().unwrap().remove(&term);
            Ev::Ok
        }
        Req::Shutdown => {
            kill_all(srv);
            log("shutdown requested");
            std::process::exit(0);
        }
    }))
}

fn kill_all(srv: &Server) {
    for t in srv.terms.lock().unwrap().values() {
        let _ = t.killer.lock().unwrap().kill();
    }
}

fn serve_conn(srv: Arc<Server>, conn: Conn) {
    let conn_id = srv.next_conn.fetch_add(1, Ordering::SeqCst);
    srv.clients.fetch_add(1, Ordering::SeqCst);
    *srv.last_client_gone.lock().unwrap() = None;
    let (tx, rx) = channel::<Ev>();
    let mut w = conn.clone();
    let writer = thread::spawn(move || {
        for ev in rx {
            let mut line = serde_json::to_string(&ev).unwrap();
            line.push('\n');
            if w.write_all(line.as_bytes()).is_err() {
                break;
            }
        }
    });
    let mut r = BufReader::new(conn);
    let mut line = String::new();
    loop {
        line.clear();
        match r.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let ev = match serde_json::from_str::<Req>(&line) {
            Ok(req) => match handle(&srv, req, &tx, conn_id) {
                Ok(e) => e,
                Err(e) => Some(Ev::Error { msg: e.to_string() }),
            },
            Err(e) => Some(Ev::Error { msg: e.to_string() }),
        };
        if let Some(ev) = ev
            && tx.send(ev).is_err()
        {
            break;
        }
    }
    // Drop our subscriptions: the writer thread ends when every Sender is gone.
    for t in srv.terms.lock().unwrap().values() {
        t.inner.lock().unwrap().subs.retain(|(c, _)| *c != conn_id);
    }
    drop(tx);
    let _ = writer.join();
    if srv.clients.fetch_sub(1, Ordering::SeqCst) == 1 {
        *srv.last_client_gone.lock().unwrap() = Some(Instant::now());
        log("last client gone; terminals are orphaned and keep running");
    }
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let sock = args
        .get(1)
        .cloned()
        .ok_or_else(|| anyhow::anyhow!("usage: faustian-term <socket> [--orphan-secs N]"))?;
    let orphan_secs: u64 = args
        .iter()
        .position(|a| a == "--orphan-secs")
        .and_then(|i| args.get(i + 1))
        .and_then(|s| s.parse().ok())
        .unwrap_or(1800);
    #[cfg(unix)]
    let _ = std::fs::remove_file(&sock);
    let listener = ListenerOptions::new()
        .name(sock_name(&sock)?)
        .create_sync()?;
    let srv = Arc::new(Server {
        terms: Mutex::new(HashMap::new()),
        next: AtomicU64::new(1),
        next_conn: AtomicU64::new(1),
        clients: AtomicUsize::new(0),
        last_client_gone: Mutex::new(Some(Instant::now())),
    });
    {
        let srv = srv.clone();
        thread::spawn(move || {
            loop {
                thread::sleep(Duration::from_millis(250));
                let gone = *srv.last_client_gone.lock().unwrap();
                if let Some(t) = gone
                    && t.elapsed() > Duration::from_secs(orphan_secs)
                {
                    log("orphan timeout; closing all terminals");
                    kill_all(&srv);
                    std::process::exit(0);
                }
            }
        });
    }
    log(&format!("listening on {sock} (orphan {orphan_secs}s)"));
    println!("ready");
    let _ = std::io::stdout().flush();
    for conn in listener.incoming() {
        match conn {
            Ok(c) => {
                let srv = srv.clone();
                thread::spawn(move || serve_conn(srv, Conn(Arc::new(c))));
            }
            Err(e) => log(&format!("accept: {e}")),
        }
    }
    Ok(())
}
