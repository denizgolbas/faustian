//! The island on Linux: the WebKitGTK host of a155pd/wqeph2 (`s1_island_linux::host`), reused
//! as is: its own GTK thread, an X11 child of the GPUI window (X11 or XWayland).

use raw_window_handle::RawWindowHandle;
use s1_island_linux::{
    geometry::to_physical,
    host::{HostEvent, IslandHost, IslandSpec},
};
use t01_driver::page;

use super::{Msg, Sink, Slot};

pub struct Island {
    host: IslandHost,
    scale: f32,
}

impl Island {
    pub fn create(raw: RawWindowHandle, slot: Slot, sink: Sink) -> Result<Self, String> {
        let xid = match raw {
            RawWindowHandle::Xcb(h) => h.window.get(),
            RawWindowHandle::Xlib(h) => h.window as u32,
            other => return Err(format!("not an X11 window: {other:?}")),
        };
        let spec = IslandSpec {
            kind: page::KIND,
            start: page::START,
            serve: page::serve,
            allow: page::allow,
        };
        let host = IslandHost::spawn(xid, phys(slot), spec, move |event| {
            let msg = match event {
                HostEvent::Message { from, body } => Msg::Page { from, raw: body },
                HostEvent::NavigationDenied(url) | HostEvent::NewWindowDenied(url) => {
                    Msg::Denied(url)
                }
            };
            let _ = sink.unbounded_send(msg);
            vec![]
        })?;
        Ok(Self {
            host,
            scale: slot.scale,
        })
    }

    pub fn post(&self, script: &str) {
        self.host.post(script.to_string());
    }

    pub fn set_bounds(&mut self, slot: Slot) {
        self.scale = slot.scale;
        self.host.set_bounds(phys(slot));
    }
}

fn phys(s: Slot) -> s1_island_linux::geometry::PhysRect {
    to_physical(s.x, s.y, s.w, s.h, s.scale)
}
