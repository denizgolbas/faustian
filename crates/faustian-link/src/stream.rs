//! Event streams: what [`crate::Link::follow`] and [`crate::Link::subscribe`] give.

use crate::LinkError;
use crate::client::Cmd;
use faustian_proto::Event;
use serde_json::Value;
use tokio::sync::mpsc;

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
        if let Some(StreamItem::End(_)) = &item {
            self.ended = true;
        }
        item
    }
}

impl Drop for EventStream {
    fn drop(&mut self) {
        let _ = self.cmd.send(Cmd::Drop(self.id));
    }
}
