//! Keys typed through the X server (XTest) on the keys of the active layout, so they go through
//! the input method as a user's do: each letter is looked up in the server's keyboard map (the
//! layout `setxkbmap` set) and pressed on its keycode, with Shift or AltGr held for its level.
//! A letter typed as itself (a Unicode key event) would pass the input method by.

use super::plan::Key;
use x11rb::{
    connection::Connection as _,
    protocol::{
        xproto::{AtomEnum, ConnectionExt as _, InputFocus, MapState, Window},
        xtest::ConnectionExt as _,
    },
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};

const SHIFT_L: u32 = 0xffe1;
const LEVEL3: u32 = 0xfe03;
const CONTROL_L: u32 = 0xffe3;
const INSERT: u32 = 0xff63;
const F10: u32 = 0xffc7;
const TAB: u32 = 0xff09;
const RETURN: u32 = 0xff0d;
const ESCAPE: u32 = 0xff1b;
const PAUSE: u32 = 0xff13;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// The X server, with its keyboard map as the layout set it.
pub struct Keyboard {
    x: RustConnection,
    min: u8,
    per: usize,
    syms: Vec<u32>,
}

impl Keyboard {
    /// The X server of `DISPLAY`, its keyboard map read now (after the layout is set).
    pub fn new() -> Result<Self, String> {
        let (x, _) = RustConnection::connect(None).map_err(|e| format!("X connection: {e}"))?;
        let setup = x.setup();
        let (min, max) = (setup.min_keycode, setup.max_keycode);
        let map = x
            .get_keyboard_mapping(min, max - min + 1)
            .map_err(err)?
            .reply()
            .map_err(err)?;
        let per = usize::from(map.keysyms_per_keycode.max(1));
        Ok(Self {
            x,
            min,
            per,
            syms: map.keysyms,
        })
    }

    /// The keycode `sym` is on and its level there (0 plain, 1 Shift, 2 AltGr, 3 both): the
    /// core map lists a key's first group as levels 1 and 2, then the second group, then
    /// levels 3 and 4.
    fn find(&self, sym: u32) -> Option<(u8, u8)> {
        const LEVELS: [(usize, u8); 4] = [(0, 0), (1, 1), (4, 2), (5, 3)];
        LEVELS.iter().find_map(|&(at, level)| {
            self.syms
                .chunks(self.per)
                .position(|syms| syms.get(at) == Some(&sym))
                .map(|i| (self.min + i as u8, level))
        })
    }

    fn code(&self, sym: u32) -> Result<u8, String> {
        self.find(sym)
            .map(|(c, _)| c)
            .ok_or_else(|| format!("no key for keysym {sym:#x} in the layout"))
    }

    fn fake(&self, kind: u8, code: u8) -> Result<(), String> {
        let root = self.x.setup().roots[0].root;
        self.x
            .xtest_fake_input(kind, code, x11rb::CURRENT_TIME, root, 0, 0, 0)
            .map_err(err)?;
        Ok(())
    }

    /// `sym` pressed and let go on its key, with its level's modifiers held.
    fn press_sym(&self, sym: u32) -> Result<(), String> {
        self.press_with(&[], sym)
    }

    /// `sym` pressed and let go on its key with `with` (modifier keysyms) held as well as its
    /// level's modifiers.
    fn press_with(&self, with: &[u32], sym: u32) -> Result<(), String> {
        let (code, level) = self
            .find(sym)
            .ok_or_else(|| format!("no key for keysym {sym:#x} in the layout"))?;
        let mut held = with
            .iter()
            .map(|&m| self.code(m))
            .collect::<Result<Vec<_>, _>>()?;
        if level & 1 == 1 {
            held.push(self.code(SHIFT_L)?);
        }
        if level & 2 == 2 {
            held.push(self.code(LEVEL3)?);
        }
        // 2 = KeyPress, 3 = KeyRelease.
        for &m in &held {
            self.fake(2, m)?;
        }
        self.fake(2, code)?;
        self.fake(3, code)?;
        for &m in held.iter().rev() {
            self.fake(3, m)?;
        }
        self.x.sync().map_err(err)
    }

    /// `key` typed.
    pub fn press(&self, key: Key) -> Result<(), String> {
        match key {
            Key::Char(c) => self.press_sym(keysym(c)).map_err(|e| format!("{c:?}: {e}")),
            Key::Ctrl(c) => self
                .press_with(&[CONTROL_L], keysym(c))
                .map_err(|e| format!("Ctrl+{c:?}: {e}")),
            Key::ShiftInsert => self.press_with(&[SHIFT_L], INSERT),
            Key::ShiftF10 => self.press_with(&[SHIFT_L], F10),
            Key::Tab => self.press_sym(TAB),
            Key::Return => self.press_sym(RETURN),
            Key::Escape => self.press_sym(ESCAPE),
            Key::Pause => self.press_sym(PAUSE),
        }
    }

    /// Each of `keys` typed, in order.
    pub fn type_keys(&self, keys: &[Key]) -> Result<(), String> {
        keys.iter().try_for_each(|&k| self.press(k))
    }

    /// The X input focus to window `w` (no window manager under Xvfb gives it), with the
    /// pointer off every window first, in a corner of the screen `w` does not cover: a key goes
    /// to the focus window, or to a window inside it under the pointer, and a page under the
    /// pointer as the window gets the focus is told it has it too.
    pub fn focus(&self, w: Window) -> Result<(), String> {
        let screen = &self.x.setup().roots[0];
        let g = self.x.get_geometry(w).map_err(err)?.reply().map_err(err)?;
        let (sx, sy) = (
            screen.width_in_pixels as i16 - 1,
            screen.height_in_pixels as i16 - 1,
        );
        let (px, py) = if sx < g.x + g.width as i16 || sy < g.y + g.height as i16 {
            if g.x < 1 && g.y < 1 {
                return Err(format!(
                    "window {w} covers the screen ({}x{})",
                    g.width, g.height
                ));
            }
            (0, 0)
        } else {
            (sx, sy)
        };
        // 6 = MotionNotify, absolute on the root window.
        self.x
            .xtest_fake_input(6, 0, x11rb::CURRENT_TIME, screen.root, px, py, 0)
            .map_err(err)?;
        self.x.sync().map_err(err)?;
        self.x
            .set_input_focus(InputFocus::PARENT, w, x11rb::CURRENT_TIME)
            .map_err(err)?
            .check()
            .map_err(err)?;
        self.x.sync().map_err(err)
    }

    /// Window `w`'s class (`WM_CLASS`) and type (`_NET_WM_WINDOW_TYPE`), as words.
    pub fn describe(&self, w: Window) -> String {
        let atom = |name: &[u8]| {
            self.x
                .intern_atom(false, name)
                .ok()
                .and_then(|c| c.reply().ok())
                .map(|r| r.atom)
        };
        let class = self
            .x
            .get_property(false, w, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 64)
            .ok()
            .and_then(|c| c.reply().ok())
            .map(|p| {
                String::from_utf8_lossy(&p.value)
                    .replace('\0', " ")
                    .trim()
                    .to_string()
            })
            .unwrap_or_default();
        let kind = atom(b"_NET_WM_WINDOW_TYPE")
            .and_then(|t| {
                self.x
                    .get_property(false, w, t, AtomEnum::ATOM, 0, 4)
                    .ok()
                    .and_then(|c| c.reply().ok())
            })
            .and_then(|p| p.value32().and_then(|mut v| v.next()))
            .and_then(|a| self.x.get_atom_name(a).ok().and_then(|c| c.reply().ok()))
            .map(|n| String::from_utf8_lossy(&n.name).to_string())
            .unwrap_or_default();
        format!("class {class:?}, type {kind:?}")
    }

    /// A picture of window `w` (a menu) as the X server shows it, written as a PNG to `to`: what
    /// the menu offers, for the run's artifact. Read from the root window over the menu's place,
    /// cut to the screen (a menu's own window refuses GetImage with Match). Taken once; a picture
    /// of one colour (the menu not drawn yet) is an error, not waited out.
    pub fn picture(&self, w: Window, to: &std::path::Path) -> Result<(), String> {
        use x11rb::protocol::xproto::ImageFormat;
        let screen = &self.x.setup().roots[0];
        let root = screen.root;
        let geo = self.x.get_geometry(w).map_err(err)?.reply().map_err(err)?;
        let at = self
            .x
            .translate_coordinates(w, root, 0, 0)
            .map_err(err)?
            .reply()
            .map_err(err)?;
        let (x0, y0) = (at.dst_x.max(0), at.dst_y.max(0));
        let x1 =
            (i32::from(at.dst_x) + i32::from(geo.width)).min(i32::from(screen.width_in_pixels));
        let y1 =
            (i32::from(at.dst_y) + i32::from(geo.height)).min(i32::from(screen.height_in_pixels));
        let width = u16::try_from(x1 - i32::from(x0)).map_err(err)?;
        let height = u16::try_from(y1 - i32::from(y0)).map_err(err)?;
        if width == 0 || height == 0 {
            return Err(format!("the menu {w} is off the screen"));
        }
        let data = self
            .x
            .get_image(ImageFormat::Z_PIXMAP, root, x0, y0, width, height, !0)
            .map_err(err)?
            .reply()
            .map_err(err)?
            .data;
        // A 24 bit screen: four bytes a pixel, blue, green, red, unused.
        if data.len() < usize::from(width) * usize::from(height) * 4 {
            return Err(format!("{} bytes for {width}x{height}", data.len()));
        }
        let px = data.chunks_exact(4);
        if px.clone().all(|p| p[..3] == data[..3]) {
            return Err(format!("the menu {w} was one colour (not drawn yet)"));
        }
        let rgb: Vec<u8> = px.flat_map(|p| [p[2], p[1], p[0]]).collect();
        image::RgbImage::from_raw(u32::from(width), u32::from(height), rgb)
            .ok_or_else(|| "picture size".to_string())?
            .save(to)
            .map_err(|e| format!("{}: {e}", to.display()))
    }

    /// The one shown top-level window of a process this test started (GPUI and GTK set
    /// `_NET_WM_PID`), but for `except`: the app's, not the input method's panel's (nor the
    /// reference view's, when it is still open).
    pub fn child_window(&self, except: &[Window]) -> Result<Window, String> {
        let root = self.x.setup().roots[0].root;
        let atom = self
            .x
            .intern_atom(false, b"_NET_WM_PID")
            .map_err(err)?
            .reply()
            .map_err(err)?
            .atom;
        let mut found = Vec::new();
        for w in self
            .x
            .query_tree(root)
            .map_err(err)?
            .reply()
            .map_err(err)?
            .children
        {
            let shown = self
                .x
                .get_window_attributes(w)
                .map_err(err)?
                .reply()
                .is_ok_and(|a| a.map_state == MapState::VIEWABLE);
            let pid = self
                .x
                .get_property(false, w, atom, AtomEnum::CARDINAL, 0, 1)
                .map_err(err)?
                .reply()
                .ok()
                .and_then(|p| p.value32().and_then(|mut v| v.next()));
            if shown
                && !except.contains(&w)
                && let Some(pid) = pid
            {
                found.push((w, pid, parent(pid) == Some(std::process::id())));
            }
        }
        match found.iter().filter(|f| f.2).collect::<Vec<_>>().as_slice() {
            [one] => Ok(one.0),
            _ => Err(format!(
                "not one shown window of the test's own child (window, pid, ours): {found:?}"
            )),
        }
    }
}

/// A menu or popup (an override-redirect top-level window) shown or gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Popup {
    Shown(Window),
    Gone(Window),
}

/// The X server's menus and popups as they are shown and go, from now on: a thread of its own
/// with its own connection takes the root window's structure events and passes these on.
pub fn popups_watched() -> Result<std::sync::mpsc::Receiver<Popup>, String> {
    use x11rb::protocol::{
        Event,
        xproto::{ChangeWindowAttributesAux, EventMask},
    };
    let (x, screen) = x11rb::connect(None).map_err(err)?;
    let root = x.setup().roots[screen].root;
    x.change_window_attributes(
        root,
        &ChangeWindowAttributesAux::new().event_mask(EventMask::SUBSTRUCTURE_NOTIFY),
    )
    .map_err(err)?
    .check()
    .map_err(err)?;
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        while let Ok(e) = x.wait_for_event() {
            let popup = match e {
                Event::MapNotify(m) if m.override_redirect => Popup::Shown(m.window),
                Event::UnmapNotify(u) => Popup::Gone(u.window),
                _ => continue,
            };
            if tell.send(popup).is_err() {
                return;
            }
        }
    });
    Ok(told)
}

/// The parent of process `pid` (`/proc/<pid>/status`).
fn parent(pid: u32) -> Option<u32> {
    std::fs::read_to_string(format!("/proc/{pid}/status"))
        .ok()?
        .lines()
        .find_map(|l| l.strip_prefix("PPid:"))?
        .trim()
        .parse()
        .ok()
}

/// The keysym of `c`: a Latin-1 letter is its own code, the Turkish letters outside it have
/// the Latin-2 and Latin-3 keysyms the `tr` layouts use, anything else its Unicode keysym.
pub fn keysym(c: char) -> u32 {
    match c {
        'ğ' => 0x2bb,
        'Ğ' => 0x2ab,
        'ı' => 0x2b9,
        'İ' => 0x2a9,
        'ş' => 0x1ba,
        'Ş' => 0x1aa,
        ' '..='~' | '\u{a0}'..='\u{ff}' => c as u32,
        c => 0x0100_0000 | c as u32,
    }
}
