//! HUB-12 acceptance: `remote/hub.log` rotates at 10 MB × 3.

use faustian_hub_life::RotatingLog;
use faustian_hub_life::log::{FILES, MAX_BYTES};
use std::path::Path;

fn size(p: &Path) -> u64 {
    std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)
}

fn files_in(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    v.sort();
    v
}

/// The real limits: 10 MiB per file, three files. 45 MiB of 1 KiB lines go through; what is
/// left is exactly three files, none over 10 MiB, the newest lines in `hub.log`, and the lines
/// in order across `.2` → `.1` → `hub.log`.
#[test]
fn rotates_at_ten_megabytes_keeping_three_files() {
    assert_eq!(MAX_BYTES, 10 * 1024 * 1024);
    assert_eq!(FILES, 3);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("remote").join("hub.log");
    let mut log = RotatingLog::open(&path).unwrap();

    let line_len = 1024usize; // with the newline
    let lines = (45 * 1024 * 1024) / line_len;
    let pad = "x".repeat(line_len - 1 - 10);
    for i in 0..lines {
        log.write_line(&format!("{i:010}{pad}")).unwrap();
    }
    log.flush().unwrap();
    drop(log);

    assert_eq!(
        files_in(path.parent().unwrap()),
        ["hub.log", "hub.log.1", "hub.log.2"]
    );
    let r1 = path.with_file_name("hub.log.1");
    let r2 = path.with_file_name("hub.log.2");
    for p in [&path, &r1, &r2] {
        assert!(size(p) <= MAX_BYTES, "{} is {} bytes", p.display(), size(p));
        assert_eq!(size(p) % line_len as u64, 0, "no line is split");
    }
    // 10 MiB holds exactly 10240 lines of 1 KiB, so the rotated files are full.
    assert_eq!(size(&r1), MAX_BYTES);
    assert_eq!(size(&r2), MAX_BYTES);

    let first = |p: &Path| -> u64 {
        let s = std::fs::read_to_string(p).unwrap();
        s[..10].parse().unwrap()
    };
    let last = |p: &Path| -> u64 {
        let s = std::fs::read_to_string(p).unwrap();
        let l = s.trim_end().lines().last().unwrap();
        l[..10].parse().unwrap()
    };
    assert_eq!(last(&path), lines as u64 - 1, "newest line in hub.log");
    assert_eq!(last(&r2) + 1, first(&r1), ".2 continues into .1");
    assert_eq!(last(&r1) + 1, first(&path), ".1 continues into hub.log");
    // 45 MiB written, 30 MiB kept at most: the oldest went.
    assert!(first(&r2) > 0);
}

#[test]
fn reopening_appends_and_counts_what_is_there() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("hub.log");
    {
        let mut log = RotatingLog::with_limits(&path, 100, 3).unwrap();
        log.write_line(&"a".repeat(59)).unwrap(); // 60 bytes
    }
    let mut log = RotatingLog::with_limits(&path, 100, 3).unwrap();
    log.write_line(&"b".repeat(29)).unwrap(); // 90 bytes, still fits
    assert_eq!(files_in(dir.path()), ["hub.log"]);
    log.write_line(&"c".repeat(19)).unwrap(); // 110 > 100: rotate first
    drop(log);
    assert_eq!(files_in(dir.path()), ["hub.log", "hub.log.1"]);
    assert_eq!(size(&path), 20);
    assert_eq!(size(&dir.path().join("hub.log.1")), 90);
}

#[test]
fn a_line_longer_than_the_limit_goes_alone_into_a_fresh_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("hub.log");
    let mut log = RotatingLog::with_limits(&path, 100, 3).unwrap();
    log.write_line("short").unwrap();
    log.write_line(&"L".repeat(250)).unwrap();
    log.write_line("after").unwrap();
    drop(log);
    assert_eq!(
        std::fs::read_to_string(dir.path().join("hub.log.2")).unwrap(),
        "short\n"
    );
    assert_eq!(size(&dir.path().join("hub.log.1")), 251);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "after\n");
}

#[test]
fn event_lines_have_v2s_shape() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("hub.log");
    let mut log = RotatingLog::open(&path).unwrap();
    log.event(
        1_798_196_645_123,
        "idle exit",
        Some(&serde_json::json!({"after": 600})),
    )
    .unwrap();
    log.event(1_798_196_645_123, "started", None).unwrap();
    drop(log);
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "2026-12-25T11:04:05.123Z idle exit {\"after\":600}\n2026-12-25T11:04:05.123Z started\n"
    );
}

#[cfg(unix)]
#[test]
fn log_files_are_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("hub.log");
    let mut log = RotatingLog::with_limits(&path, 10, 3).unwrap();
    for _ in 0..5 {
        log.write_line("0123456789").unwrap();
    }
    drop(log);
    for name in ["hub.log", "hub.log.1", "hub.log.2"] {
        let mode = std::fs::metadata(dir.path().join(name))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600, "{name}");
    }
}

#[test]
fn a_first_line_over_the_limit_does_not_rotate_an_empty_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("hub.log");
    let mut log = RotatingLog::with_limits(&path, 10, 3).unwrap();
    log.write_line(&"L".repeat(50)).unwrap();
    drop(log);
    assert_eq!(files_in(dir.path()), ["hub.log"]);
    assert_eq!(size(&path), 51);
}
