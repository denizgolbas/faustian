//! Fails on its first attempt in a run and passes on the retry (marker file per nextest run).
#[test]
fn passes_only_on_retry() {
    let run = std::env::var("NEXTEST_RUN_ID").unwrap_or_else(|_| "local".into());
    let marker = std::env::temp_dir().join(format!("rmt1nm-flaky-{run}"));
    if !marker.exists() {
        std::fs::write(&marker, "seen").unwrap();
        panic!("first attempt fails on purpose");
    }
}
