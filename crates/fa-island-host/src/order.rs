//! The order in which a page gets what the host hands it, where envelopes and scripts reach the
//! page by two ways that keep no order between each other (WebView2: an envelope as a web
//! message, `PostWebMessageAsJson`; a script by `ExecuteScript`).
//!
//! An envelope goes as a web message once the page's bridge has spoken in its document (it
//! listens for messages from its start, `bridge.js`): no script per envelope, so WebView2 keeps
//! no script text per envelope. Before that, and for any other script or read, the text goes as
//! a script, as every envelope did before. The page is given things in the order they were
//! posted:
//!
//! - a script waits until the page has had every message posted before it: the host asks the
//!   page how many it has had ([`PROBE`], a script that is always the same) until that is all
//!   of them;
//! - nothing goes after a script until WebView2 says the script has finished.
//!
//! Messages among themselves, and scripts among themselves, keep their order on their own. A
//! new document (a navigation) starts the count again; until its bridge speaks, all goes as
//! scripts. A page that does not answer the count in [`PATIENCE`] is not waited for further.
//!
//! Only the bookkeeping is here; `win.rs` does the engine's calls.

use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

/// Asks the page how many web messages its bridge has had in this document; `null` where
/// there is no bridge.
pub(crate) const PROBE: &str =
    "window.__faustian&&window.__faustian.got?window.__faustian.got():null";

/// How long a script waits for the page to have had the messages before it.
pub(crate) const PATIENCE: Duration = Duration::from_secs(2);

/// A script for the page, with what is done with its result (a read), if anything.
pub(crate) struct Call {
    pub script: String,
    pub done: Option<Box<dyn FnOnce(String)>>,
}

/// What the host does next with WebView2.
pub(crate) enum Step {
    /// Posts this envelope's JSON as a web message. Already counted: say [`Order::lost`] if
    /// WebView2 refused it.
    Message(String),
    /// Runs [`PROBE`]; its answer goes to [`Order::probed`] with this generation.
    Probe(u64),
    /// Runs this script; say [`Order::finished`] when WebView2 has.
    Run(Call),
}

/// One page's queue and counts.
#[derive(Default)]
pub(crate) struct Order {
    /// The page's bridge has spoken in this document: it takes envelopes as web messages.
    ready: bool,
    /// Web messages posted to this document.
    sent: u64,
    /// Web messages the page said it had.
    seen: u64,
    /// A script or a probe is with WebView2: what comes next waits for it.
    running: bool,
    /// Since when the script at the head has waited for the page's count.
    since: Option<Instant>,
    /// Which document: a probe's answer from an earlier one counts for nothing.
    generation: u64,
    waiting: VecDeque<Call>,
}

impl Order {
    pub fn push(&mut self, call: Call) {
        self.waiting.push_back(call);
    }

    /// The page's bridge spoke: from now on envelopes go as web messages.
    pub fn spoke(&mut self) {
        self.ready = true;
    }

    /// A new document starts: its bridge has had nothing yet and has not spoken.
    pub fn restart(&mut self) {
        self.ready = false;
        self.sent = 0;
        self.seen = 0;
        self.since = None;
        self.generation += 1;
    }

    /// What to do next; none while a script is with WebView2 or nothing waits.
    pub fn next(&mut self, now: Instant) -> Option<Step> {
        if self.running {
            return None;
        }
        let head = self.waiting.front()?;
        if head.done.is_none()
            && self.ready
            && let Some(json) = s1_bridge::envelope::page_json(&head.script)
        {
            let json = json.to_string();
            self.waiting.pop_front();
            self.sent += 1;
            return Some(Step::Message(json));
        }
        if self.seen < self.sent {
            let since = *self.since.get_or_insert(now);
            if now.duration_since(since) < PATIENCE {
                self.running = true;
                return Some(Step::Probe(self.generation));
            }
            errln!("fa-island-host: the page did not count its messages in time");
            self.seen = self.sent;
        }
        self.since = None;
        self.running = true;
        self.waiting.pop_front().map(Step::Run)
    }

    /// WebView2 refused the last [`Step::Message`]: the page will not count it.
    pub fn lost(&mut self) {
        self.sent -= 1;
    }

    /// The script handed over last has finished.
    pub fn finished(&mut self) {
        self.running = false;
    }

    /// The page's answer to [`PROBE`] of `generation`: a count, or anything else where the page
    /// has no bridge to wait for.
    pub fn probed(&mut self, generation: u64, answer: &str) {
        self.running = false;
        if generation != self.generation {
            return;
        }
        self.seen = match answer.trim().parse::<u64>() {
            Ok(n) => n.max(self.seen),
            Err(_) => self.sent,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script(s: &str) -> Call {
        Call {
            script: s.into(),
            done: None,
        }
    }

    fn envelope(n: u32) -> Call {
        let env =
            s1_bridge::envelope::parse(&format!(r#"{{"v":1,"t":"sys.ping","b":{{"n":{n}}}}}"#))
                .unwrap();
        script(&env.to_page_script())
    }

    fn what(step: Option<Step>) -> String {
        match step {
            None => "none".into(),
            Some(Step::Message(json)) => format!("message {json}"),
            Some(Step::Probe(g)) => format!("probe {g}"),
            Some(Step::Run(call)) => format!("run {}", call.script),
        }
    }

    /// Before the page's bridge speaks, an envelope goes as the script it is, one at a time;
    /// after, as a web message, with no wait.
    #[test]
    fn envelopes_go_as_messages_once_the_bridge_has_spoken() {
        let now = Instant::now();
        let mut o = Order::default();
        o.push(envelope(1));
        o.push(envelope(2));
        assert!(what(o.next(now)).starts_with("run window.__faustian"));
        assert_eq!(what(o.next(now)), "none", "the script is with WebView2");
        o.finished();
        o.spoke();
        assert_eq!(
            what(o.next(now)),
            r#"message {"v":1,"t":"sys.ping","b":{"n":2}}"#
        );
        assert_eq!(what(o.next(now)), "none");
    }

    /// A script after messages waits until the page has counted them; what comes after the
    /// script waits until it has finished.
    #[test]
    fn a_script_runs_after_the_messages_before_it_and_before_those_after_it() {
        let now = Instant::now();
        let mut o = Order::default();
        o.spoke();
        o.push(envelope(1));
        o.push(envelope(2));
        o.push(script("window.frame()"));
        o.push(envelope(3));
        assert!(what(o.next(now)).starts_with("message"));
        assert!(what(o.next(now)).starts_with("message"));
        assert_eq!(what(o.next(now)), "probe 0");
        assert_eq!(what(o.next(now)), "none", "the probe is with WebView2");
        o.probed(0, "1");
        assert_eq!(what(o.next(now)), "probe 0", "one of two counted");
        o.probed(0, "2");
        assert_eq!(what(o.next(now)), "run window.frame()");
        assert_eq!(what(o.next(now)), "none", "the script runs");
        o.finished();
        assert_eq!(
            what(o.next(now)),
            r#"message {"v":1,"t":"sys.ping","b":{"n":3}}"#
        );
    }

    /// A read is a script even when its text is an envelope's: it is not posted as a message.
    #[test]
    fn a_read_is_never_a_message() {
        let mut o = Order::default();
        o.spoke();
        let mut read = envelope(1);
        read.done = Some(Box::new(|_| {}));
        o.push(read);
        assert!(what(o.next(Instant::now())).starts_with("run window.__faustian"));
    }

    /// A page with no bridge (`null`), a page that never counts them all, and a refused message
    /// hold nothing up for good.
    #[test]
    fn a_page_that_cannot_count_holds_nothing_up() {
        let now = Instant::now();
        let mut o = Order::default();
        o.spoke();
        o.push(envelope(1));
        o.push(script("a()"));
        assert!(what(o.next(now)).starts_with("message"));
        assert_eq!(what(o.next(now)), "probe 0");
        o.probed(0, "null");
        assert_eq!(what(o.next(now)), "run a()");
        o.finished();

        o.push(envelope(2));
        o.push(script("b()"));
        assert!(what(o.next(now)).starts_with("message"));
        assert_eq!(what(o.next(now)), "probe 0");
        o.probed(0, "1");
        assert_eq!(
            what(o.next(now + PATIENCE)),
            "run b()",
            "waited long enough"
        );
        o.finished();

        o.push(envelope(3));
        o.push(script("c()"));
        assert!(what(o.next(now)).starts_with("message"));
        o.lost();
        assert_eq!(
            what(o.next(now)),
            "run c()",
            "the refused message is not waited for"
        );
    }

    /// A new document counts again from nothing and takes envelopes as scripts until its
    /// bridge speaks; a probe's answer from the document before counts for nothing.
    #[test]
    fn a_new_document_starts_the_count_again() {
        let now = Instant::now();
        let mut o = Order::default();
        o.spoke();
        o.push(envelope(1));
        o.push(script("a()"));
        assert!(what(o.next(now)).starts_with("message"));
        assert_eq!(what(o.next(now)), "probe 0");
        o.restart();
        o.probed(0, "7");
        assert_eq!(
            what(o.next(now)),
            "run a()",
            "nothing was posted to this document"
        );
        o.finished();
        o.push(envelope(2));
        assert!(what(o.next(now)).starts_with("run window.__faustian"));
        o.finished();
        o.spoke();
        o.push(envelope(3));
        o.push(script("b()"));
        assert!(what(o.next(now)).starts_with("message"));
        assert_eq!(what(o.next(now)), "probe 1");
        // The probe asks the bridge's count and is the same script every time.
        assert!(PROBE.contains("window.__faustian.got()"), "{PROBE}");
    }
}
