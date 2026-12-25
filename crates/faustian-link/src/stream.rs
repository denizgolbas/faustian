//! Event streams: what [`crate::Link::follow`] and [`crate::Link::subscribe`] give.

use crate::LinkError;
use crate::client::Cmd;
use faustian_proto::Event;
use serde_json::Value;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::sync::mpsc;

/// The link's end of a stream. Events are capped in count and in bytes (their size on the wire):
/// a reader that falls behind by either gets its stream ended ([`StreamTx::event`] says so)
/// rather than the link holding events without bound (plan/05 §3.8.1 rule 1). Other items always
/// go; there are a handful per reconnect.
pub(crate) struct StreamTx {
    tx: mpsc::UnboundedSender<(StreamItem, usize)>,
    held: Arc<Held>,
    cap_items: usize,
    cap_bytes: usize,
    /// The size of the event that did not fit, for the error text.
    refused: AtomicUsize,
}

/// What a stream holds for its reader.
#[derive(Default)]
pub(crate) struct Held {
    items: AtomicUsize,
    bytes: AtomicUsize,
}

impl StreamTx {
    pub(crate) fn new(
        cap_items: usize,
        cap_bytes: usize,
    ) -> (
        Self,
        mpsc::UnboundedReceiver<(StreamItem, usize)>,
        Arc<Held>,
    ) {
        let (tx, rx) = mpsc::unbounded_channel();
        let held = Arc::new(Held::default());
        let me = StreamTx {
            tx,
            held: held.clone(),
            cap_items: cap_items.max(1),
            cap_bytes: cap_bytes.max(1),
            refused: AtomicUsize::new(0),
        };
        (me, rx, held)
    }

    /// Queues an event of `bytes` on the wire; `false` (and nothing queued) when the reader
    /// would then be more than the caps behind. The caps are on a backlog: an event is always
    /// taken when nothing is queued, whatever its size (the codec's frame limit bounds one
    /// message), so a reader that keeps up never meets them.
    pub(crate) fn event(&self, e: Event, bytes: usize) -> bool {
        let items = self.held.items.load(Ordering::Acquire);
        let held = self.held.bytes.load(Ordering::Acquire);
        if items > 0 && (items >= self.cap_items || held.saturating_add(bytes) > self.cap_bytes) {
            self.refused.store(bytes, Ordering::Release);
            return false;
        }
        self.put(StreamItem::Event(e), bytes);
        true
    }

    /// Queues an item that always goes (not counted against the byte cap).
    pub(crate) fn send(&self, item: StreamItem) {
        self.put(item, 0);
    }

    fn put(&self, item: StreamItem, bytes: usize) {
        // Counted before it can be taken, so the reader's decrement never goes below zero.
        self.held.items.fetch_add(1, Ordering::AcqRel);
        self.held.bytes.fetch_add(bytes, Ordering::AcqRel);
        if self.tx.send((item, bytes)).is_err() {
            self.held.items.fetch_sub(1, Ordering::AcqRel);
            self.held.bytes.fetch_sub(bytes, Ordering::AcqRel);
        }
    }

    /// Why the stream is over its caps, for the error text.
    pub(crate) fn why_full(&self) -> String {
        let items = self.held.items.load(Ordering::Acquire);
        let bytes = self.held.bytes.load(Ordering::Acquire);
        format!(
            "{items} unread items of {bytes} bytes, and the next ({} bytes) would pass the cap \
             of {} items or {} bytes",
            self.refused.load(Ordering::Acquire),
            self.cap_items,
            self.cap_bytes
        )
    }
}

/// One item of an event stream.
#[derive(Debug, Clone)]
pub enum StreamItem {
    /// An event of this follow or subscription, in order; duplicates after a resume are dropped.
    Event(Event),
    /// The connection dropped; the link is reconnecting (only with reconnect on).
    Disconnected(LinkError),
    /// The stream is back after a reconnect. `exact`: the hub resumes from the last `seq` this
    /// stream saw, so the events that follow continue it with nothing lost and nothing twice.
    /// Not exact: the hub has no `seq` for it (v2's `chat.follow`), so changes made while
    /// disconnected are not replayed; re-read the state (`data` is the hub's new answer).
    Resumed { exact: bool, data: Value },
    /// The hub could not replay what was missed (the epoch changed or `seq` left its ring):
    /// `data` is a fresh answer (a new tail); drop what was kept and start from it.
    Reset(Value),
    /// The stream ended: the chat closed (after its `chat.gone` event), the link was closed, or
    /// reconnecting is off or gave up. Nothing follows.
    End(LinkError),
}

/// A stream of events. Dropping it ends the follow or subscription at the hub.
pub struct EventStream {
    pub(crate) id: u64,
    pub(crate) rx: mpsc::UnboundedReceiver<(StreamItem, usize)>,
    /// What is queued and not yet taken (shared with [`StreamTx`]).
    pub(crate) held: Arc<Held>,
    pub(crate) cmd: mpsc::UnboundedSender<Cmd>,
    pub(crate) ended: bool,
}

impl EventStream {
    /// The next item; `None` after [`StreamItem::End`].
    pub async fn next(&mut self) -> Option<StreamItem> {
        if self.ended {
            return None;
        }
        let item = self.rx.recv().await;
        let item = self.took(item);
        match &item {
            Some(StreamItem::End(_)) | None => self.ended = true,
            _ => {}
        }
        item
    }

    /// The next item if one is ready.
    pub fn try_next(&mut self) -> Option<StreamItem> {
        if self.ended {
            return None;
        }
        let item = self.rx.try_recv().ok();
        let item = self.took(item);
        if let Some(StreamItem::End(_)) = &item {
            self.ended = true;
        }
        item
    }
}

impl EventStream {
    fn took(&self, item: Option<(StreamItem, usize)>) -> Option<StreamItem> {
        let (item, bytes) = item?;
        self.held.items.fetch_sub(1, Ordering::AcqRel);
        self.held.bytes.fetch_sub(bytes, Ordering::AcqRel);
        Some(item)
    }
}

impl Drop for EventStream {
    fn drop(&mut self) {
        let _ = self.cmd.send(Cmd::Drop(self.id));
    }
}
