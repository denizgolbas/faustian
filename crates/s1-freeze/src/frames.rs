//! What a screen capture of the window shows during a freeze, read from a few pixels.
//!
//! The window is laid out so that each state has its own colours (see [`Layout`]):
//! - two **markers**, one in the native top bar and one in a native strip under the island,
//!   turn magenta in the same GPUI frame as the popup, so a capture tells which GPUI frame was
//!   on screen; when they disagree, the capture read the window while a frame was half out;
//! - the **popup** is a flat magenta box in the middle of the island;
//! - the **island** shows four flat quadrants (the page), whether live or as the snapshot;
//! - the **empty slot** (no web view, no snapshot) is a dark grey of its own.
//!
//! From those, a capture is one of the [`Seen`] states. A flash is any capture where the
//! marker says the popup frame is up but the popup is not visible (the web view still covers
//! it), or where the island shows the empty slot.

use serde::Serialize;

pub type Rgb = [u8; 3];

/// Page quadrant colours (assets/index.css), top-left, top-right, bottom-left, bottom-right.
pub const QUADRANTS: [Rgb; 4] = [
    [0x30, 0xa4, 0x6c],
    [0x00, 0x91, 0xff],
    [0xff, 0xb2, 0x24],
    [0xe5, 0x48, 0x4d],
];
pub const POPUP: Rgb = [0xd6, 0x40, 0x9f];
pub const MARKER_ON: Rgb = POPUP;
pub const MARKER_OFF: Rgb = [0x60, 0x64, 0x6c];
/// The island slot with nothing in it (no web view and no snapshot drawn).
pub const EMPTY_SLOT: Rgb = [0x26, 0x26, 0x26];

/// Each channel within this of the wanted colour.
pub const TOLERANCE: u8 = 24;

pub fn near(a: Rgb, b: Rgb) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= TOLERANCE)
}

/// A captured image, BGRA rows, top-down, `w * 4` bytes per row.
#[derive(Clone)]
pub struct Capture {
    pub w: u32,
    pub h: u32,
    pub bgra: Vec<u8>,
}

impl Capture {
    pub fn px(&self, x: u32, y: u32) -> Option<Rgb> {
        if x >= self.w || y >= self.h {
            return None;
        }
        let i = ((y * self.w + x) * 4) as usize;
        let p = self.bgra.get(i..i + 4)?;
        Some([p[2], p[1], p[0]])
    }
}

/// Where to look, in physical pixels of the window's client area.
#[derive(Debug, Clone, Serialize)]
pub struct Layout {
    pub marker: (u32, u32),
    /// The second marker, below the island.
    pub marker2: (u32, u32),
    /// Inside the popup box.
    pub popup: Vec<(u32, u32)>,
    /// Inside the island, outside the popup, one per quadrant (same order as [`QUADRANTS`]).
    pub island: Vec<(u32, u32)>,
}

impl Layout {
    /// The layout for an island at `(x, y, w, h)` with the popup `(pw, ph)` centred in it.
    pub fn new(
        (marker, marker2): ((u32, u32), (u32, u32)),
        island: (u32, u32, u32, u32),
        popup: (u32, u32),
    ) -> Self {
        let (x, y, w, h) = island;
        let (cx, cy) = (x + w / 2, y + h / 2);
        let (pw, ph) = popup;
        let popup = vec![
            (cx, cy),
            (cx - pw / 3, cy - ph / 3),
            (cx + pw / 3, cy + ph / 3),
        ];
        // Quadrant centres are w/4 and 3w/4 across; the popup is narrower than w/2.
        let island = vec![
            (x + w / 8, y + h / 4),
            (x + w - w / 8, y + h / 4),
            (x + w / 8, y + h - h / 4),
            (x + w - w / 8, y + h - h / 4),
        ];
        Self {
            marker,
            marker2,
            popup,
            island,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Seen {
    /// Marker off, page visible, no popup: before the popup frame, or after it closed.
    Live,
    /// Marker on, popup visible, the page (snapshot) around it: the frozen state.
    Frozen,
    /// Marker on but the popup is not visible: the web view still covers it. A flash.
    Covered,
    /// The island shows the empty slot. A flash.
    Hole,
    /// The island is one flat colour that is not the page (a web view mapped but not painted
    /// yet: black on X11, white elsewhere). A flash.
    Blank,
    /// Popup visible with the markers off: GPUI drew half a frame. Never expected.
    Torn,
    /// The two markers disagree: the capture caught the window between two GPUI frames.
    /// Says nothing about the island; counted, not a flash.
    Mixed,
    /// Anything else (colours not recognised).
    Unknown,
}

impl Seen {
    pub fn is_flash(self) -> bool {
        matches!(self, Self::Covered | Self::Hole | Self::Blank | Self::Torn)
    }
}

pub fn classify(c: &Capture, l: &Layout) -> Seen {
    let (Some(marker), Some(marker2)) =
        (c.px(l.marker.0, l.marker.1), c.px(l.marker2.0, l.marker2.1))
    else {
        return Seen::Unknown;
    };
    let popup_seen = l
        .popup
        .iter()
        .all(|&(x, y)| c.px(x, y).is_some_and(|p| near(p, POPUP)));
    let island: Vec<Option<Rgb>> = l.island.iter().map(|&(x, y)| c.px(x, y)).collect();
    let page_seen = island
        .iter()
        .zip(QUADRANTS)
        .all(|(p, want)| p.is_some_and(|p| near(p, want)));
    let hole = island
        .iter()
        .any(|p| p.is_some_and(|p| near(p, EMPTY_SLOT)))
        || l.popup
            .iter()
            .any(|&(x, y)| c.px(x, y).is_some_and(|p| near(p, EMPTY_SLOT)));
    let on = near(marker, MARKER_ON) && near(marker2, MARKER_ON);
    let off = near(marker, MARKER_OFF) && near(marker2, MARKER_OFF);
    if hole {
        return Seen::Hole;
    }
    // All four island points the same colour, and not the page's: a blank web view.
    if let Some(Some(first)) = island.first()
        && island.iter().all(|p| p.is_some_and(|p| near(p, *first)))
        && !QUADRANTS.iter().any(|q| near(*first, *q))
    {
        return Seen::Blank;
    }
    let one_on = near(marker, MARKER_ON) || near(marker2, MARKER_ON);
    let one_off = near(marker, MARKER_OFF) || near(marker2, MARKER_OFF);
    if one_on && one_off {
        return Seen::Mixed;
    }
    match (on, off, popup_seen, page_seen) {
        (true, _, true, true) => Seen::Frozen,
        (true, _, false, true) => Seen::Covered,
        (_, true, true, _) => Seen::Torn,
        (_, true, false, true) => Seen::Live,
        _ => Seen::Unknown,
    }
}

/// Mean absolute difference per channel (0–255) and the share of pixels off by more than
/// [`TOLERANCE`] in any channel, between `a`'s rectangle at `(ax, ay)` and `b` at `(bx, by)`,
/// `w × h` pixels, skipping the rectangle `skip` (in `a`'s coordinates; the popup).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Diff {
    pub mean: f64,
    pub over: f64,
    pub pixels: u64,
}

#[allow(clippy::too_many_arguments)]
pub fn diff(
    a: &Capture,
    (ax, ay): (u32, u32),
    b: &Capture,
    (bx, by): (u32, u32),
    (w, h): (u32, u32),
    skip: Option<(u32, u32, u32, u32)>,
) -> Option<Diff> {
    let (mut sum, mut over, mut n) = (0u64, 0u64, 0u64);
    for y in 0..h {
        for x in 0..w {
            let (px, py) = (ax + x, ay + y);
            if let Some((sx, sy, sw, sh)) = skip
                && px >= sx
                && px < sx + sw
                && py >= sy
                && py < sy + sh
            {
                continue;
            }
            let p = a.px(px, py)?;
            let q = b.px(bx + x, by + y)?;
            let d: Vec<u8> = p.iter().zip(q).map(|(u, v)| u.abs_diff(v)).collect();
            sum += d.iter().map(|&v| v as u64).sum::<u64>();
            if d.iter().any(|&v| v > TOLERANCE) {
                over += 1;
            }
            n += 1;
        }
    }
    (n > 0).then(|| Diff {
        mean: sum as f64 / (n * 3) as f64,
        over: over as f64 / n as f64,
        pixels: n,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: u32 = 200;
    const H: u32 = 140;

    fn layout() -> Layout {
        Layout::new(((190, 5), (190, 138)), (0, 20, 200, 118), (60, 40))
    }

    /// A synthetic window: marker, page quadrants in the island, optional popup or hole.
    fn window(marker: Rgb, popup: Option<Rgb>, hole: bool) -> Capture {
        window2(marker, marker, popup, hole)
    }

    fn window2(marker: Rgb, marker2: Rgb, popup: Option<Rgb>, hole: bool) -> Capture {
        let mut c = Capture {
            w: W,
            h: H,
            bgra: vec![0; (W * H * 4) as usize],
        };
        let mut put = |x: u32, y: u32, rgb: Rgb| {
            let i = ((y * W + x) * 4) as usize;
            c.bgra[i..i + 4].copy_from_slice(&[rgb[2], rgb[1], rgb[0], 255]);
        };
        for y in 0..H {
            for x in 0..W {
                let rgb = if y >= 138 {
                    if (185..195).contains(&x) {
                        marker2
                    } else {
                        [0x2a, 0x2c, 0x33]
                    }
                } else if y < 20 {
                    if (185..195).contains(&x) && y < 10 {
                        marker
                    } else {
                        [0x3e, 0x63, 0xdd]
                    }
                } else if hole {
                    EMPTY_SLOT
                } else if let Some(p) =
                    popup.filter(|_| (70..130).contains(&x) && (60..100).contains(&y))
                {
                    p
                } else {
                    let q = (x >= 100) as usize + 2 * (y >= 80) as usize;
                    QUADRANTS[q]
                };
                put(x, y, rgb);
            }
        }
        c
    }

    #[test]
    fn states() {
        let l = layout();
        assert_eq!(classify(&window(MARKER_OFF, None, false), &l), Seen::Live);
        assert_eq!(
            classify(&window(MARKER_ON, Some(POPUP), false), &l),
            Seen::Frozen
        );
        assert_eq!(classify(&window(MARKER_ON, None, false), &l), Seen::Covered);
        assert_eq!(classify(&window(MARKER_ON, None, true), &l), Seen::Hole);
        assert_eq!(classify(&window(MARKER_OFF, None, true), &l), Seen::Hole);
        let mut black = window(MARKER_ON, None, false);
        for y in 20..138 {
            for x in 0..W {
                let i = ((y * W + x) * 4) as usize;
                black.bgra[i..i + 3].copy_from_slice(&[0, 0, 0]);
            }
        }
        assert_eq!(classify(&black, &l), Seen::Blank);
        assert!(Seen::Blank.is_flash());
        assert_eq!(
            classify(&window(MARKER_OFF, Some(POPUP), false), &l),
            Seen::Torn
        );
        assert_eq!(classify(&window([0, 0, 0], None, false), &l), Seen::Unknown);
        assert_eq!(
            classify(&window2(MARKER_ON, MARKER_OFF, None, false), &l),
            Seen::Mixed
        );
        assert_eq!(
            classify(&window2(MARKER_OFF, MARKER_ON, Some(POPUP), false), &l),
            Seen::Mixed
        );
        assert!(!Seen::Mixed.is_flash());
        assert!(Seen::Covered.is_flash() && Seen::Hole.is_flash() && !Seen::Frozen.is_flash());
    }

    #[test]
    fn diff_counts_only_outside_the_popup() {
        let live = window(MARKER_OFF, None, false);
        let frozen = window(MARKER_ON, Some(POPUP), false);
        let same = diff(&live, (0, 20), &live, (0, 20), (200, 118), None).unwrap();
        assert_eq!((same.mean, same.over), (0.0, 0.0));
        let popup = (70, 60, 60, 40);
        let d = diff(&live, (0, 20), &frozen, (0, 20), (200, 118), Some(popup)).unwrap();
        assert_eq!((d.mean, d.over), (0.0, 0.0));
        assert_eq!(d.pixels, 200 * 118 - 60 * 40);
        let d = diff(&live, (0, 20), &frozen, (0, 20), (200, 118), None).unwrap();
        assert!(d.over > 0.09 && d.over < 0.11, "{d:?}");
        assert!(diff(&live, (0, 0), &live, (10, 0), (200, 1), None).is_none());
    }
}
