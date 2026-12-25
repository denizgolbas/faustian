//! Event streams: what [`crate::Link::follow`] and [`crate::Link::subscribe`] give.

use crate::LinkError;
use crate::client::Cmd;
use faustian_proto::Event;
use serde_json::Value;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::sync::mpsc;

/// The link's end of a stream. Events are capped: a reader that falls `cap` items behind gets
/// its stream ended ([`StreamTx::event`] says so) rather than the link holding them without bound
/// (plan/05 §3.8.1 rule 1). Other items always go; there are a handful per reconnect.
pub(crate) struct StreamTx {
    tx: mpsc::UnboundedSender<StreamItem>,
    queued: Arc<AtomicUsize>,
    cap: usize,
}

impl StreamTx {
    pub(crate) fn new(cap: usize) -> (Self, mpsc::UnboundedReceiver<StreamItem>, Arc<AtomicUsize>) {
        let (tx, rx) = mpsc::unbounded_channel();
        let queued = Arc::new(AtomicUsize::new(0));
        let me = StreamTx {
            tx,
            queued: queued.clone(),
            cap: cap.max(1),
        };
        (me, rx, queued)
    }

    /// Queues an event; `false` (and nothing queued) when the reader is `cap` items behind.
    pub(crate) fn event(&self, e: Event) -> bool {
        if self.queued.load(Ordering::Acquire) >= self.cap {
            return false;
        }
        self.send(StreamItem::Event(e));
        true
    }

    pub(crate) fn send(&self, item: StreamItem) {
        // Counted before it can be taken, so the reader's decrement never goes below zero.
        self.queued.fetch_add(1, Ordering::AcqRel);
        if self.tx.send(item).is_err() {
            self.queued.fetch_sub(1, Ordering::AcqRel);
        }
    }

    pub(crate) fn cap(&self) -> usize {
        self.cap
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
    pub(crate) rx: mpsc::UnboundedReceiver<StreamItem>,
    /// Items queued and not yet taken (shared with [`StreamTx`]).
    pub(crate) queued: Arc<AtomicUsize>,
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
        self.took(&item);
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
        self.took(&item);
        if let Some(StreamItem::End(_)) = &item {
            self.ended = true;
        }
        item
    }
}

impl EventStream {
    fn took(&self, item: &Option<StreamItem>) {
        if item.is_some() {
            self.queued.fetch_sub(1, Ordering::AcqRel);
        }
    }
}

impl Drop for EventStream {
    fn drop(&mut self) {
        let _ = self.cmd.send(Cmd::Drop(self.id));
    }
}
