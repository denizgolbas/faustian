//! The end of the user's session reaches the hub on Windows (yhlmru): logging off, shutting down
//! or restarting the machine. Faustian starts the hub with no console, so no console event
//! reaches it; Windows tells the session's end to every top-level window, hidden ones too, and
//! the hub has one for that (`crates/faustiand/src/session_end.rs`). This test does what Windows
//! does: it finds the hub's window and sends it `WM_QUERYENDSESSION`, then `WM_ENDSESSION`.
#![cfg(windows)]

mod guard;
mod kept;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use serde_json::{Value, json};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    ENDSESSION_LOGOFF, EnumWindows, GetClassNameW, GetWindowThreadProcessId, SMTO_ABORTIFHUNG,
    SendMessageTimeoutW, WM_ENDSESSION, WM_QUERYENDSESSION,
};

/// The hub's session window's class (`faustiand::session_end::CLASS`), written out: the test
/// says the same before the hub has one.
const CLASS: &str = "FaustianHubSession";

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(tempfile::tempdir().unwrap())
}

async fn lines_said(c: &HubClient, chat: &str) -> usize {
    let page: Value = c
        .call_raw("chat.page", json!({"chat": chat, "tail": 5}))
        .await
        .unwrap();
    page.to_string().matches("line ").count()
}

/// The top-level windows of process `pid` whose class is [`CLASS`], hidden ones too.
fn session_windows(pid: u32) -> Vec<HWND> {
    struct Look {
        pid: u32,
        found: Vec<HWND>,
    }
    unsafe extern "system" fn each(hwnd: HWND, look: LPARAM) -> i32 {
        // SAFETY: `look` is the `Look` given to EnumWindows below, alive across it.
        let look = unsafe { &mut *(look as *mut Look) };
        let mut owner = 0u32;
        // SAFETY: a window the system gave, and a place for its process id.
        unsafe { GetWindowThreadProcessId(hwnd, &mut owner) };
        if owner == look.pid {
            let mut name = [0u16; 64];
            // SAFETY: the buffer and its length.
            let n = unsafe { GetClassNameW(hwnd, name.as_mut_ptr(), name.len() as i32) };
            if String::from_utf16_lossy(&name[..n.max(0) as usize]) == CLASS {
                look.found.push(hwnd);
            }
        }
        1
    }
    let mut look = Look {
        pid,
        found: Vec::new(),
    };
    // SAFETY: the callback reads `look` only while EnumWindows runs.
    unsafe { EnumWindows(Some(each), &mut look as *mut Look as LPARAM) };
    look.found
}

/// `msg` sent to `hwnd` as Windows sends it, waiting at most `limit`: its answer, or `None` when
/// it did not answer in time.
fn send(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM, limit: Duration) -> Option<isize> {
    let mut answer = 0usize;
    // SAFETY: a window of the hub's and a place for its answer.
    let r = unsafe {
        SendMessageTimeoutW(
            hwnd,
            msg,
            w,
            l,
            SMTO_ABORTIFHUNG,
            limit.as_millis() as u32,
            &mut answer,
        )
    };
    (r != 0).then_some(answer as isize)
}

/// Twice, a hub whose three agents stream an answer (a line each 50 ms) is told the session
/// ends: by logging off (`ENDSESSION_LOGOFF`), then by the machine shutting down (no flag). It
/// says yes to `WM_QUERYENDSESSION` (it never holds the session up), and after `WM_ENDSESSION`
/// it is gone within 5 s, its agents with it, as on one SIGTERM elsewhere (5bzzdj). Its chats
/// are kept whole, with what the agents had said ([`kept::kept`]).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_end_of_the_session_ends_a_hub_whose_agents_are_at_work() {
    for (round, how) in [("log off", ENDSESSION_LOGOFF as LPARAM), ("shut down", 0)] {
        let dir = scratch();
        let root = Root::from_flag(dir.path().join("h"));
        let opts = || {
            let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
            o.starter.program = Some(
                HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
                    .own_home()
                    .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub"))
                    .env("FAUSTIAN_SAVE_TICK_MS", kept::SAVE_TICK_MS),
            );
            o
        };
        let c = HubClient::connect(opts()).await.unwrap();
        let hub = faustian_hub_life::hub_json::read(&root.hub_json())
            .unwrap()
            .expect("hub.json")
            .pid;
        let mut chats = Vec::new();
        let mut agents = Vec::new();
        for n in 0..3 {
            let work = dir.path().join(format!("w{n}"));
            std::fs::create_dir_all(&work).unwrap();
            let chat = c
                .call_raw(
                    "agent.start",
                    json!({"account": "claude", "folder": work.to_string_lossy(), "prompt": "slow 30s"}),
                )
                .await
                .unwrap()["chat"]
                .as_str()
                .unwrap()
                .to_string();
            chats.push(chat);
            agents.push(work.join("stub.pid"));
        }
        let mut check = tokio::time::interval(Duration::from_millis(50));
        tokio::time::timeout(Duration::from_secs(15), async {
            loop {
                let mut all = true;
                for chat in &chats {
                    all &= lines_said(&c, chat).await > 0;
                }
                if all {
                    break;
                }
                check.tick().await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("{round}: the agents stream"));
        let agents: Vec<u32> = agents
            .iter()
            .map(|p| std::fs::read_to_string(p).unwrap().trim().parse().unwrap())
            .collect();

        // Past the first line, which is written as the answer begins: the rest only the stop
        // writes.
        let seen = kept::said_lines(&c, &chats).await;

        let windows = session_windows(hub);
        assert_eq!(
            windows.len(),
            1,
            "{round}: the hub's session window, of class {CLASS}"
        );
        let metrics = c.call_raw("hub.metrics", json!({})).await.unwrap();
        assert_eq!(metrics["sessionEnd"], "window", "{round}: {metrics}");
        // A window handle is a number to another process: carried to the blocking threads so.
        let hwnd = windows[0] as usize;

        // As Windows asks: may the session end? Yes.
        let asked = tokio::task::spawn_blocking(move || {
            send(
                hwnd as HWND,
                WM_QUERYENDSESSION,
                0,
                how,
                Duration::from_secs(5),
            )
        });
        assert_eq!(
            asked.await.unwrap(),
            Some(1),
            "{round}: it holds nothing up"
        );
        // It ends. The window answers once the hub has stopped, within 4 s.
        let sent = Instant::now();
        let ended = tokio::task::spawn_blocking(move || {
            send(hwnd as HWND, WM_ENDSESSION, 1, how, Duration::from_secs(10))
        });
        while pid_alive(hub) && sent.elapsed() < Duration::from_secs(5) {
            check.tick().await;
        }
        assert!(
            !pid_alive(hub),
            "{round}: the hub still runs 5 s after the session's end"
        );
        let _ = ended.await;
        let gone = Instant::now() + Duration::from_secs(3);
        while agents.iter().any(|a| pid_alive(*a)) && Instant::now() < gone {
            check.tick().await;
        }
        for a in &agents {
            assert!(!pid_alive(*a), "{round}: agent {a} outlived its hub");
        }
        drop(c);
        kept::kept(&root, opts(), &chats, &seen, round).await;
    }
}
