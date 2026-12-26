//! What wakes the window's tick at once when it is not ticking often (its window not active:
//! in the background, hidden): something came for it from another thread or from a page.
//! Each source that the tick reads calls [`wake`] after it adds to what the tick reads: the
//! hub thread, the panes' posts, the pages' messages and drops, the test driver.

use tokio::sync::Notify;

static WAKE: Notify = Notify::const_new();

/// The tick runs at once (or, when it is running, once more right after).
pub fn wake() {
    WAKE.notify_one();
}

/// Waits for the next [`wake`] (one that came while nothing waited counts).
pub async fn woken() {
    WAKE.notified().await;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A wake that comes before anything waits is not lost: the next wait ends at once.
    #[test]
    fn a_wake_before_the_wait_is_kept() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        wake();
        let woke = rt.block_on(async {
            tokio::time::timeout(std::time::Duration::from_secs(5), woken()).await
        });
        assert!(woke.is_ok());
    }
}
