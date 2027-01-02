//! Real PTYs, no real shell: each terminal runs this test binary again as a small probe program
//! (`FT_PROBE=<mode>`, the `probe` test below), with an empty environment and a scratch home, so
//! no test reads the user's shell settings.

use std::io::{BufRead, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use faustian_term::{Exit, Output, Size, Spawn, Start, Terminal, Viewer};

const WAIT: Duration = Duration::from_secs(20);

/// The probe program. Not a test of its own: without `FT_PROBE` it returns at once.
#[test]
fn probe() {
    let Ok(mode) = std::env::var("FT_PROBE") else {
        return;
    };
    let mut out = std::io::stdout();
    let lines = || std::io::stdin().lock().lines().map_while(Result::ok);
    match mode.as_str() {
        "hello" => {
            println!("probe-hello");
            let code = std::env::var("FT_CODE").map_or(0, |c| c.parse().unwrap());
            out.flush().unwrap();
            std::process::exit(code);
        }
        "echo" => {
            println!("ready");
            for line in lines() {
                let line = line.trim_end_matches('\r');
                if line == "quit" {
                    std::process::exit(0);
                }
                println!("got:{line}");
            }
        }
        "flood" => {
            for i in 0..2000 {
                println!("line {i}");
            }
            println!("flood-end");
            for line in lines() {
                if line.trim_end() == "quit" {
                    std::process::exit(0);
                }
            }
        }
        "env" => {
            let var = |k: &str| std::env::var(k).unwrap_or_else(|_| "none".into());
            println!("home={}", var("HOME"));
            println!("term={}", var("TERM"));
            println!("faustian={}", var("FAUSTIAN_PROBE_SECRET"));
            std::process::exit(0);
        }
        // A terminal inside the terminal, from this process's environment (which has a
        // FAUSTIAN_ variable): the inner program must not see it.
        "nested" => {
            let mut spawn = probe_spawn("env", Path::new(&std::env::var("HOME").unwrap()));
            spawn.inherit_env = true;
            spawn.env.clear();
            spawn.env.push(("FT_PROBE".into(), "env".into()));
            let t = Terminal::open(spawn).unwrap();
            let (start, v) = t.attach(Some(0));
            let text = read_until(&v, start, |s| s.contains("faustian="));
            let seen = text
                .lines()
                .find(|l| l.starts_with("faustian="))
                .unwrap()
                .trim_end()
                .to_string();
            println!("inner {seen}");
            std::process::exit(0);
        }
        // Starts a child at once, which starts one of its own at once (both in `$HOME/pids`),
        // says the child's pid, then waits for input.
        "tree" => {
            let child = hold(2);
            println!("child={child}");
            for _ in lines() {}
            park();
        }
        // A process the terminal cannot end on its own: it ignores the hang-up (Unix) and has no
        // console to be closed with (Windows). Starts `FT_DEPTH` more below it, then waits.
        "hold" => {
            // SAFETY: setting a signal disposition; no handler code runs.
            #[cfg(unix)]
            unsafe {
                libc::signal(libc::SIGHUP, libc::SIG_IGN)
            };
            let depth: u32 = std::env::var("FT_DEPTH").map_or(0, |d| d.parse().unwrap());
            if depth > 0 {
                hold(depth);
            }
            park();
        }
        "hang" => park(),
        // Runs a child as a shell runs a program (on Unix: hands it the terminal's foreground, in
        // a group of its own; Windows has no groups, the child is only started), says its pid,
        // and takes the foreground back once it ends.
        "group" => {
            let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
            cmd.args(probe_args()).env("FT_PROBE", "hang");
            #[cfg(unix)]
            std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
            let mut child = cmd.spawn().unwrap();
            let pid = child.id();
            // SAFETY: a signal disposition (a group in the background may set the foreground
            // only so), and the terminal's foreground group, on this process's own terminal.
            #[cfg(unix)]
            unsafe {
                libc::signal(libc::SIGTTOU, libc::SIG_IGN);
                libc::tcsetpgrp(0, pid as libc::pid_t);
            }
            println!("fg={pid}");
            out.flush().unwrap();
            let _ = child.wait();
            // SAFETY: as above.
            #[cfg(unix)]
            unsafe {
                libc::tcsetpgrp(0, libc::getpgrp())
            };
            println!("back");
            out.flush().unwrap();
            park();
        }
        #[cfg(unix)]
        "stubborn" => {
            // SAFETY: setting a signal disposition; no handler code runs.
            unsafe { libc::signal(libc::SIGHUP, libc::SIG_IGN) };
            println!("ready");
            park();
        }
        #[cfg(unix)]
        "query" => {
            print!("\x1b[6n");
            out.flush().unwrap();
            for line in lines() {
                println!("got:{line:?}");
            }
        }
        #[cfg(unix)]
        "size" => {
            println!("ready");
            for _ in lines() {
                // SAFETY: TIOCGWINSZ fills the winsize it is given.
                let mut ws: libc::winsize = unsafe { std::mem::zeroed() };
                unsafe { libc::ioctl(0, libc::TIOCGWINSZ, &mut ws) };
                println!("size={}x{}", ws.ws_col, ws.ws_row);
            }
        }
        other => panic!("unknown probe mode {other}"),
    }
    std::process::exit(0);
}

/// Starts a `hold` probe at once with `depth - 1` more below it, notes its pid in `$HOME/pids`
/// and gives it.
fn hold(depth: u32) -> u32 {
    let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
    cmd.args(probe_args())
        .env("FT_PROBE", "hold")
        .env("FT_DEPTH", (depth - 1).to_string())
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        cmd.creation_flags(DETACHED_PROCESS);
    }
    let mut child = cmd.spawn().unwrap();
    let pid = child.id();
    let home = std::env::var("HOME").unwrap();
    let mut pids = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(Path::new(&home).join("pids"))
        .unwrap();
    pids.write_all(format!("{pid}\n").as_bytes()).unwrap();
    // Reaped should it end while its parent runs.
    std::thread::spawn(move || child.wait());
    pid
}

fn park() -> ! {
    loop {
        std::thread::park();
    }
}

fn probe_args() -> Vec<String> {
    ["probe", "--exact", "--nocapture", "--test-threads=1", "-q"]
        .map(String::from)
        .to_vec()
}

/// The probe in `mode`, with an empty environment but for what a program needs to start.
fn probe_spawn(mode: &str, home: &Path) -> Spawn {
    let exe = std::env::current_exe().unwrap();
    let mut s = Spawn::program(exe.to_string_lossy(), &[]);
    s.args = probe_args();
    s.inherit_env = false;
    let home = home.to_string_lossy().to_string();
    s.env = vec![
        ("FT_PROBE".into(), mode.into()),
        ("HOME".into(), home.clone()),
        ("USERPROFILE".into(), home.clone()),
        ("TMPDIR".into(), home.clone()),
        ("TEMP".into(), home.clone()),
        ("TMP".into(), home),
    ];
    for k in ["PATH", "SystemRoot", "SystemDrive", "windir"] {
        if let Ok(v) = std::env::var(k) {
            s.env.push((k.into(), v));
        }
    }
    s.size = Size { cols: 80, rows: 24 };
    s
}

fn start_text(start: &Start) -> String {
    match start {
        Start::Replay { data, .. } => String::from_utf8_lossy(data).into_owned(),
        Start::Snapshot(s) => s.lines.join("\n"),
    }
}

/// What the viewer gets, from its start, until `done` holds for the text so far.
fn read_until(v: &Viewer, start: Start, done: impl Fn(&str) -> bool) -> String {
    read_more(v, start_text(&start), done)
}

/// What the viewer gets next, until `done` holds for the text so far.
fn more(v: &Viewer, done: impl Fn(&str) -> bool) -> String {
    read_more(v, String::new(), done)
}

fn read_more(v: &Viewer, mut text: String, done: impl Fn(&str) -> bool) -> String {
    let deadline = Instant::now() + WAIT;
    while !done(&text) {
        let left = deadline.saturating_duration_since(Instant::now());
        match v.recv_timeout(left) {
            Ok(Output::Bytes { data, .. }) => text.push_str(&String::from_utf8_lossy(&data)),
            Ok(Output::Gap { snapshot, .. }) => text.push_str(&snapshot.lines.join("\n")),
            Ok(Output::Exit(e)) => panic!("exited ({e:?}) before the text came: {text:?}"),
            Err(e) => panic!("{e:?} while waiting; so far: {text:?}"),
        }
    }
    text
}

/// Reads the viewer until the exit.
fn read_exit(v: &Viewer) -> (String, Exit) {
    let mut text = String::new();
    let deadline = Instant::now() + WAIT;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match v.recv_timeout(left) {
            Ok(Output::Bytes { data, .. }) => text.push_str(&String::from_utf8_lossy(&data)),
            Ok(Output::Gap { .. }) => {}
            Ok(Output::Exit(e)) => return (text, e),
            Err(e) => panic!("{e:?} while waiting for the exit; so far: {text:?}"),
        }
    }
}

#[test]
fn output_reaches_a_viewer_and_the_exit_code_comes_after() {
    let home = tempfile::tempdir().unwrap();
    let mut spawn = probe_spawn("hello", home.path());
    spawn.env.push(("FT_CODE".into(), "3".into()));
    let t = Terminal::open(spawn).unwrap();
    let (start, v) = t.attach(Some(0));
    let mut text = start_text(&start);
    let (rest, exit) = read_exit(&v);
    text.push_str(&rest);
    assert!(text.contains("probe-hello"), "{text:?}");
    assert_eq!(exit.code, 3);
    assert!(!exit.closed);
    assert_eq!(t.exit(), Some(exit.clone()));
    // Closing an ended terminal sends nothing and changes nothing.
    t.close();
    assert_eq!(t.exit(), Some(exit));
}

#[test]
fn on_exit_is_called_when_the_program_ends_and_at_once_after() {
    let home = tempfile::tempdir().unwrap();
    let t = Terminal::open(probe_spawn("hello", home.path())).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let first = tx.clone();
    t.on_exit(move || first.send("first").unwrap());
    assert_eq!(rx.recv_timeout(WAIT).unwrap(), "first");
    assert!(t.exit().is_some(), "called once the exit is known");
    t.on_exit(move || tx.send("after").unwrap());
    assert_eq!(
        rx.try_recv().unwrap(),
        "after",
        "an ended terminal calls at once"
    );
}

#[test]
fn on_exit_with_is_given_the_exit_when_the_program_ends_and_at_once_after() {
    let home = tempfile::tempdir().unwrap();
    let mut spawn = probe_spawn("hello", home.path());
    spawn.env.push(("FT_CODE".into(), "3".into()));
    let t = Terminal::open(spawn).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let first = tx.clone();
    t.on_exit_with(move |exit| first.send(("first", exit.code, exit.closed)).unwrap());
    assert_eq!(rx.recv_timeout(WAIT).unwrap(), ("first", 3, false));
    t.on_exit_with(move |exit| tx.send(("after", exit.code, exit.closed)).unwrap());
    assert_eq!(
        rx.try_recv().unwrap(),
        ("after", 3, false),
        "an ended terminal calls at once, with its exit"
    );
}

#[test]
fn input_reaches_the_program() {
    let home = tempfile::tempdir().unwrap();
    let t = Terminal::open(probe_spawn("echo", home.path())).unwrap();
    let (start, v) = t.attach(Some(0));
    read_until(&v, start, |s| s.contains("ready"));
    t.write(b"abc\r").unwrap();
    more(&v, |s| s.contains("got:abc"));
    t.write(b"quit\r").unwrap();
    let (_, exit) = read_exit(&v);
    assert_eq!(exit.code, 0);
}

#[test]
fn a_late_viewer_gets_a_snapshot_then_the_new_output() {
    let home = tempfile::tempdir().unwrap();
    let t = Terminal::open(probe_spawn("echo", home.path())).unwrap();
    let (start, first) = t.attach(Some(0));
    read_until(&first, start, |s| s.contains("ready"));
    t.write(b"one\r").unwrap();
    more(&first, |s| s.contains("got:one"));

    let (start, late) = t.attach(None);
    let Start::Snapshot(snap) = &start else {
        panic!("a first attach without an offset starts with a snapshot")
    };
    assert!(
        snap.lines.iter().any(|l| l == "got:one"),
        "{:?}",
        snap.lines
    );
    let at = snap.at;
    t.write(b"two\r").unwrap();
    let first = match late.recv_timeout(WAIT).unwrap() {
        Output::Bytes { at: first_at, data } => {
            assert_eq!(first_at, at, "no gap, no repeat");
            String::from_utf8_lossy(&data).into_owned()
        }
        other => panic!("{other:?}"),
    };
    read_more(&late, first, |s| s.contains("got:two"));
}

#[test]
fn a_viewer_that_comes_back_gets_what_it_missed_from_the_ring() {
    let home = tempfile::tempdir().unwrap();
    let t = Terminal::open(probe_spawn("echo", home.path())).unwrap();
    let (start, v) = t.attach(Some(0));
    read_until(&v, start, |s| s.contains("ready"));
    let left_at = t.offset();
    drop(v);

    let (start, watch) = t.attach(None);
    t.write(b"missed\r").unwrap();
    read_until(&watch, start, |s| s.contains("got:missed"));

    let (start, back) = t.attach(Some(left_at));
    match &start {
        Start::Replay { from, data } => {
            assert_eq!(*from, left_at);
            assert!(String::from_utf8_lossy(data).contains("got:missed"));
            assert_eq!(start.end(), t.offset());
        }
        other => panic!("{other:?}"),
    }
    drop(back);
}

#[test]
fn a_slow_viewer_is_skipped_to_a_snapshot() {
    let home = tempfile::tempdir().unwrap();
    let t = Terminal::open(probe_spawn("flood", home.path())).unwrap();
    let (slow_start, slow) = t.attach_with_limit(Some(0), 1024);
    let (start, fast) = t.attach(Some(0));
    read_until(&fast, start, |s| s.contains("flood-end"));

    // The slow viewer read nothing so far: it gets at most its limit, then a gap whose
    // snapshot shows the end of the flood.
    let mut sent = 0;
    let (from, snap) = loop {
        match slow.recv_timeout(WAIT).unwrap() {
            Output::Bytes { data, .. } => sent += data.len(),
            Output::Gap { from, snapshot } => break (from, snapshot),
            other => panic!("{other:?}"),
        }
    };
    assert!(sent <= 1024, "{sent} bytes sent over a 1024-byte limit");
    assert_eq!(
        from,
        slow_start.end() + sent as u64,
        "the gap starts where the bytes stopped"
    );
    assert!(snap.at > from);
    assert!(
        snap.lines.iter().any(|l| l == "flood-end"),
        "{:?}",
        snap.lines
    );
    assert_eq!(slow.pending(), 0);

    // After the gap it goes on from the snapshot's end.
    t.write(b"quit\r").unwrap();
    let mut next = snap.at;
    loop {
        match slow.recv_timeout(WAIT).unwrap() {
            Output::Bytes { at, data } => {
                assert_eq!(at, next);
                next += data.len() as u64;
            }
            Output::Exit(e) => {
                assert_eq!(e.code, 0);
                break;
            }
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn the_program_gets_only_the_environment_it_is_given() {
    let home = tempfile::tempdir().unwrap();
    let t = Terminal::open(probe_spawn("env", home.path())).unwrap();
    let (start, v) = t.attach(Some(0));
    let text = read_until(&v, start, |s| s.contains("faustian="));
    assert!(
        text.contains(&format!("home={}", home.path().display())),
        "{text:?}"
    );
    assert!(text.contains("term=xterm-256color"), "{text:?}");
    assert!(text.contains("faustian=none"), "{text:?}");
}

#[test]
fn a_closed_viewer_gets_what_was_sent_then_nothing() {
    let home = tempfile::tempdir().unwrap();
    let t = Terminal::open(probe_spawn("echo", home.path())).unwrap();
    let (start, v) = t.attach(Some(0));
    read_until(&v, start, |s| s.contains("ready"));
    let closer = v.closer();
    let waiting = std::thread::spawn(move || {
        // Blocks until the closer ends it, from the test's thread.
        loop {
            match v.recv_timeout(WAIT) {
                Ok(_) => continue,
                Err(e) => return e,
            }
        }
    });
    closer.close();
    assert_eq!(
        waiting.join().unwrap(),
        std::sync::mpsc::RecvTimeoutError::Disconnected
    );
    // The terminal goes on for others.
    let (start, other) = t.attach(None);
    t.write(b"still\r").unwrap();
    read_until(&other, start, |s| s.contains("got:still"));
}

#[test]
fn faustian_variables_are_not_inherited() {
    let home = tempfile::tempdir().unwrap();
    let mut spawn = probe_spawn("nested", home.path());
    spawn
        .env
        .push(("FAUSTIAN_PROBE_SECRET".into(), "leaked".into()));
    let t = Terminal::open(spawn).unwrap();
    let (start, v) = t.attach(Some(0));
    let text = read_until(&v, start, |s| s.contains("inner faustian="));
    assert!(text.contains("inner faustian=none"), "{text:?}");
}

/// Closing ends the program and all it started, even what it started at once and what cannot
/// be ended on its own: a child that ignores the hang-up (Unix) and has no console (Windows), and
/// that child's own child. Only the process group or the job ends them; on Windows the program
/// is in its job before its first instruction, so a child started at once is in it too.
#[test]
fn close_ends_the_program_and_what_it_started() {
    let home = tempfile::tempdir().unwrap();
    let t = Terminal::open(probe_spawn("tree", home.path())).unwrap();
    let (start, v) = t.attach(Some(0));
    // The whole line: its pid is complete once the line ends.
    let text = read_until(&v, start, |s| {
        s.split("child=")
            .nth(1)
            .is_some_and(|rest| rest.contains('\n'))
    });
    let child: u32 = text
        .lines()
        .find_map(|l| l.split("child=").nth(1))
        .map(|rest| {
            rest.chars()
                .take_while(char::is_ascii_digit)
                .collect::<String>()
        })
        .unwrap()
        .parse()
        .unwrap();
    // The child and its own child, once both are noted.
    let deadline = Instant::now() + WAIT;
    let tree: Vec<u32> = loop {
        let noted = std::fs::read_to_string(home.path().join("pids")).unwrap_or_default();
        let pids: Vec<u32> = noted.lines().filter_map(|l| l.parse().ok()).collect();
        if pids.len() == 2 {
            break pids;
        }
        assert!(Instant::now() < deadline, "noted so far: {noted:?}");
        // sleep-ok: polling another process's file, there is no event to wait on
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(tree[0], child);
    let pid = t.pid().unwrap();
    assert!(tree.iter().all(|p| alive(*p)) && alive(pid));
    t.close();
    let (_, exit) = read_exit(&v);
    assert!(exit.closed, "{exit:?}");
    let deadline = Instant::now() + WAIT;
    while alive(pid) || tree.iter().any(|p| alive(*p)) {
        if Instant::now() > deadline {
            let left: Vec<u32> = tree.iter().copied().filter(|p| alive(*p)).collect();
            // Not left running when the test fails.
            #[cfg(unix)]
            for p in &left {
                // SAFETY: ends a process this test's probe started.
                unsafe { libc::kill(*p as libc::pid_t, libc::SIGKILL) };
            }
            panic!("left running after the close: {left:?} of {tree:?}");
        }
        // sleep-ok: polling another process's end, there is no event to wait on
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(unix)]
#[test]
fn close_kills_a_program_that_ignores_the_hang_up() {
    let home = tempfile::tempdir().unwrap();
    let mut spawn = probe_spawn("stubborn", home.path());
    spawn.close_grace = Duration::from_millis(200);
    let t = Terminal::open(spawn).unwrap();
    let (start, v) = t.attach(Some(0));
    read_until(&v, start, |s| s.contains("ready"));
    let asked = Instant::now();
    t.close();
    let (_, exit) = read_exit(&v);
    assert!(exit.closed);
    assert!(exit.signal.is_some(), "{exit:?}");
    assert!(asked.elapsed() >= Duration::from_millis(200));
}

#[cfg(unix)]
#[test]
fn kill_ends_at_once_a_program_that_ignores_the_hang_up() {
    let home = tempfile::tempdir().unwrap();
    let t = Terminal::open(probe_spawn("stubborn", home.path())).unwrap();
    let (start, v) = t.attach(Some(0));
    read_until(&v, start, |s| s.contains("ready"));
    // The default grace (3 s) would kill it only later: kill() does now.
    t.close();
    assert!(t.wait_timeout(Duration::from_millis(300)).is_none());
    t.kill();
    let (_, exit) = read_exit(&v);
    assert!(exit.closed && exit.signal.is_some(), "{exit:?}");
}

#[cfg(unix)]
#[test]
fn the_terminal_answers_a_cursor_position_query() {
    let home = tempfile::tempdir().unwrap();
    let t = Terminal::open(probe_spawn("query", home.path())).unwrap();
    let (start, v) = t.attach(Some(0));
    // Nobody watches the screen: the answer still reaches the program, which echoes it. The
    // viewer gets the query before the terminal writes its answer, so Enter waits for the
    // answer's echo (`^[[r;cR`, after the query): typed earlier, it would end an empty line
    // and the echo would come before the program's `got:` on its line.
    read_until(&v, start, |s| {
        s.split_once("\x1b[6n")
            .is_some_and(|(_, after)| after.contains('R'))
    });
    t.write(b"\r").unwrap();
    let text = more(&v, |s| s.contains("got:"));
    let got = text.lines().find(|l| l.starts_with("got:")).unwrap();
    assert!(
        got.contains("\\u{1b}[") && got.contains("R"),
        "the program got no cursor position: {got:?}"
    );
}

#[cfg(unix)]
#[test]
fn resize_reaches_the_program_and_the_screen() {
    let home = tempfile::tempdir().unwrap();
    let t = Terminal::open(probe_spawn("size", home.path())).unwrap();
    let (start, v) = t.attach(Some(0));
    read_until(&v, start, |s| s.contains("ready"));
    t.write(b"\r").unwrap();
    more(&v, |s| s.contains("size=80x24"));
    t.resize(Size {
        cols: 100,
        rows: 30,
    })
    .unwrap();
    t.write(b"\r").unwrap();
    more(&v, |s| s.contains("size=100x30"));
    assert_eq!(
        t.snapshot().size,
        Size {
            cols: 100,
            rows: 30
        }
    );
}

/// A terminal says who is in its foreground: its own program, then the one it runs, by its
/// name, then its own again; nothing once it has ended. (On Windows: whether its job holds
/// another process than its program.)
#[test]
fn a_terminal_says_whether_another_program_is_in_its_foreground() {
    use faustian_term::Foreground;
    let home = tempfile::tempdir().unwrap();
    let t = Terminal::open(probe_spawn("echo", home.path())).unwrap();
    let (start, v) = t.attach(Some(0));
    read_until(&v, start, |s| s.contains("ready"));
    assert_eq!(t.foreground(), Some(Foreground::Own), "at its prompt");
    t.close();
    read_exit(&v);
    assert_eq!(t.foreground(), None, "ended");

    let t = Terminal::open(probe_spawn("group", home.path())).unwrap();
    let (start, v) = t.attach(Some(0));
    let text = read_until(&v, start, |s| {
        s.split("fg=")
            .nth(1)
            .is_some_and(|rest| rest.contains('\n'))
    });
    let child: u32 = text
        .split("fg=")
        .nth(1)
        .unwrap()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap();
    let Some(Foreground::Other { pid, name }) = t.foreground() else {
        panic!("another program: {:?}", t.foreground());
    };
    assert_eq!(pid, child);
    // The system's name of this test program (Linux keeps its first 15 characters).
    let exe = std::env::current_exe().unwrap();
    let exe = exe.file_name().unwrap().to_string_lossy();
    let name = name.expect("its name");
    assert!(
        !name.is_empty() && exe.starts_with(&name),
        "{name:?} of {exe:?}"
    );
    end(child);
    more(&v, |s| s.contains("back"));
    assert_eq!(t.foreground(), Some(Foreground::Own), "its own again");
    t.close();
}

/// Ends the process `pid` at once.
fn end(pid: u32) {
    // SAFETY: ends a child a probe started.
    #[cfg(unix)]
    unsafe {
        libc::kill(pid as libc::pid_t, libc::SIGKILL)
    };
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_TERMINATE, TerminateProcess,
        };
        // SAFETY: a handle opened, used and closed here, checked first.
        unsafe {
            let process = OpenProcess(PROCESS_TERMINATE, 0, pid);
            assert!(!process.is_null(), "no process {pid}");
            TerminateProcess(process, 1);
            CloseHandle(process);
        }
    }
}

#[cfg(unix)]
fn alive(pid: u32) -> bool {
    // SAFETY: signal 0 only checks that the process exists.
    unsafe { libc::kill(pid as libc::pid_t, 0) == 0 }
}

#[cfg(windows)]
fn alive(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    // SAFETY: the handle is checked and closed here.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return false;
        }
        let mut code = 0u32;
        let ok = GetExitCodeProcess(h, &mut code);
        CloseHandle(h);
        ok != 0 && code == STILL_ACTIVE as u32
    }
}
