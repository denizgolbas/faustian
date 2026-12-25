//! `--automation` (the test driver, `src/drive.rs`) on every OS: a run whose driver cannot be
//! set up (here the driver's home has no auth file, or the build has no driver) ends with exit
//! 3 before any window opens. On macOS the driver says why (stage `automation`); on Linux and
//! Windows, where the driver is not there yet, the app refuses the run too.

mod common;

use common::{Scratch, events};

#[test]
fn a_driver_that_cannot_be_set_up_opens_no_window() {
    let s = Scratch::new();
    let home = s.dir.path().join("driver-home");
    std::fs::create_dir_all(&home).unwrap();
    let out = s.app(&[
        "--automation",
        "127.0.0.1:9",
        "--automation-home",
        home.to_str().unwrap(),
        "--exit-after-ms",
        "20000",
    ]);
    let ev = events(&out);
    assert_eq!(out.status.code(), Some(3), "{ev:?}");
    assert!(
        ev.iter().all(|e| e["event"] != "window_open"),
        "a window opened: {ev:?}"
    );
    let last = ev.last().expect("the app says why");
    #[cfg(target_os = "macos")]
    assert_eq!(
        (&last["event"], &last["stage"]),
        (&"error".into(), &"automation".into()),
        "{ev:?}"
    );
    #[cfg(not(target_os = "macos"))]
    assert!(
        last["event"] == "error" || last["event"] == "unsupported",
        "{ev:?}"
    );
}
