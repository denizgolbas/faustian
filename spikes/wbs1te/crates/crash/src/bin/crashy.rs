//! `crashy panic|segv|abort|hang|ok` — a tiny "app" that fails on purpose with capture installed.
//! Reports go to `$WBS_CRASH_DIR`.

use std::path::PathBuf;
use std::sync::Arc;

use wbs_crash::Meta;

/// Made-up values in the shape of a token, to prove the report scrubs them.
const FAKE_TOKEN: &str = "ghp_abcdefghijklmnopqrstuvwxyz0123456789";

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
fn panic_site(home: &str) {
    panic!("boom while reading {home}/secret-project/notes.txt with {FAKE_TOKEN}");
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--crash-handler") {
        return wbs_crash::run_handler(&args[2], &PathBuf::from(&args[3]));
    }
    let dir = PathBuf::from(std::env::var("WBS_CRASH_DIR").unwrap_or_else(|_| "crashes".into()));
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_default();
    let mut meta = Meta {
        version: "3.0.0-spike".into(),
        ..Default::default()
    };
    meta.probes
        .insert("crash_site".into(), crash_site as *const () as usize as u64);
    meta.probes
        .insert("hang_site".into(), hang_site as *const () as usize as u64);
    let capture = Arc::new(wbs_crash::install(&dir, meta)?);

    // Something home-shaped on the stack of the crashing thread, as a real app would have.
    let on_stack = std::hint::black_box(format!("{home}/on-the-stack.txt"));
    match args.get(1).map(String::as_str) {
        Some("panic") => panic_site(&home),
        Some("segv") => crash_site(),
        Some("abort") => std::process::abort(),
        Some("hang") => {
            capture.watch_hangs();
            hang_site()
        }
        Some("ok") => capture.beat(),
        _ => anyhow::bail!("usage: crashy panic|segv|abort|hang|ok"),
    }
    drop(on_stack);
    Ok(())
}
