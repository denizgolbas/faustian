//! `crashy panic|segv|abort|hang|ok` — a tiny "app" that fails on purpose with capture installed.
//! Reports go to `$WBS_CRASH_DIR`.
//!
//! `crashy send <crash-dir> <dsn>` — the user said yes: send every report in `<crash-dir>` as a
//! Sentry envelope to `<dsn>` (`http://<key>@<host>:<port>/<project>`).
//!
//! `WBS_TEST_NO_SCRUB=1` turns scrubbing off. It exists only in this test app, for the checker's
//! red run (`scripts/rel06-check.sh`), which must show that every secret below does reach an
//! unscrubbed report; the capture crate has no such switch.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use wbs_crash::Meta;
use wbs_crash::scrub::Scrubber;

/// Made-up values in the shape of a token, to prove the report scrubs them.
const FAKE_TOKEN: &str = "ghp_abcdefghijklmnopqrstuvwxyz0123456789";
/// A made-up signed-in account. The app knows it and names it to the scrubber.
const FAKE_ACCOUNT: &str = "zz9acct@example.invalid";

fn scrubber() -> Scrubber {
    if std::env::var("WBS_TEST_NO_SCRUB").as_deref() == Ok("1") {
        Scrubber::none()
    } else {
        Scrubber::from_env().with_secret(FAKE_ACCOUNT)
    }
}

/// The consent step: send each report folder in `dir`, oldest first.
fn send(dir: &Path, dsn: &str) -> anyhow::Result<()> {
    let dsn = wbs_crash::envelope::Dsn::parse(dsn)?;
    let mut folders: Vec<PathBuf> = match std::fs::read_dir(dir) {
        Ok(rd) => rd
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.join("report.json").exists())
            .collect(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(e.into()),
    };
    folders.sort();
    for f in &folders {
        let id = wbs_crash::envelope::send(&dsn, &wbs_crash::envelope::build(f)?)?;
        println!("sent {id}");
    }
    println!("{} report(s) sent", folders.len());
    Ok(())
}

/// The secrets the scrub check looks for, laid out in a stack buffer as UTF-8 and as UTF-16LE,
/// the way an app holds paths and names (Windows APIs take UTF-16).
fn secrets_on_stack(home: &str, user: &str) -> [u8; 512] {
    let text = format!("{home}/on-the-stack.txt {user} {FAKE_TOKEN} {FAKE_ACCOUNT}");
    let mut buf = [0u8; 512];
    let utf16: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let n = text.len().min(200);
    buf[..n].copy_from_slice(&text.as_bytes()[..n]);
    let m = utf16.len().min(buf.len() - 256);
    buf[256..256 + m].copy_from_slice(&utf16[..m]);
    buf
}

#[inline(never)]
fn crash_site() {
    // SAFETY: not safe at all, on purpose: this is the segfault under test.
    unsafe { std::ptr::null_mut::<u32>().write_volatile(0xdead) };
}

#[inline(never)]
fn hang_site() -> ! {
    let mut n = 0u64;
    loop {
        n = std::hint::black_box(n.wrapping_add(1)); // spin: the main thread never reports again
    }
}

#[inline(never)]
fn panic_site(home: &str, user: &str) {
    panic!("boom while reading {home}/secret-project/notes.txt as {user} ({FAKE_ACCOUNT}) with {FAKE_TOKEN}");
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("--crash-handler") => return wbs_crash::run_handler(&args[2], &PathBuf::from(&args[3]), scrubber()),
        Some("send") => {
            let (Some(dir), Some(dsn)) = (args.get(2), args.get(3)) else {
                anyhow::bail!("usage: crashy send <crash-dir> <dsn>");
            };
            return send(Path::new(dir), dsn);
        }
        _ => {}
    }
    let dir = PathBuf::from(std::env::var("WBS_CRASH_DIR").unwrap_or_else(|_| "crashes".into()));
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_default();
    let user = std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_default();
    let mut meta = Meta {
        version: "3.0.0-spike".into(),
        ..Default::default()
    };
    meta.probes
        .insert("crash_site".into(), crash_site as *const () as usize as u64);
    meta.probes
        .insert("hang_site".into(), hang_site as *const () as usize as u64);
    let capture = Arc::new(wbs_crash::install(&dir, meta, scrubber())?);

    // Secrets on the stack of the crashing (or hung) thread, as a real app would have them.
    let on_stack = std::hint::black_box(secrets_on_stack(&home, &user));
    match args.get(1).map(String::as_str) {
        Some("panic") => panic_site(&home, &user),
        Some("segv") => crash_site(),
        Some("abort") => std::process::abort(),
        Some("hang") => {
            capture.watch_hangs();
            hang_site()
        }
        Some("ok") => capture.beat(),
        _ => anyhow::bail!("usage: crashy panic|segv|abort|hang|ok | crashy send <crash-dir> <dsn>"),
    }
    std::hint::black_box(&on_stack);
    Ok(())
}
