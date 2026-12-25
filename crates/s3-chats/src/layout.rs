//! Where the panes are: a native top bar, the shell on the left, and to its right the chat
//! grid, three columns by two rows (six panes is the most a v3 grid shows, plan/03 §4.8).

use crate::PhysRect;

pub const TOP_BAR: f32 = 40.0;
pub const SHELL_WIDTH: f32 = 320.0;
pub const GAP: f32 = 2.0;
pub const CHATS: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    /// The window's content size in logical pixels, and its scale factor.
    pub width: f32,
    pub height: f32,
    pub scale: f32,
}

impl Layout {
    fn phys(&self, x: f32, y: f32, w: f32, h: f32) -> PhysRect {
        let p = |v: f32| (v * self.scale).round() as i32;
        PhysRect {
            x: p(x),
            y: p(y),
            w: p(x + w) - p(x),
            h: p(y + h) - p(y),
        }
    }

    pub fn shell(&self) -> PhysRect {
        self.phys(0.0, TOP_BAR, SHELL_WIDTH, self.height - TOP_BAR)
    }

    /// Chat pane `i` (0 to 5), row by row.
    pub fn chat(&self, i: usize) -> PhysRect {
        let (col, row) = ((i % 3) as f32, ((i / 3) % 2) as f32);
        let w = (self.width - SHELL_WIDTH - 3.0 * GAP) / 3.0;
        let h = (self.height - TOP_BAR - GAP) / 2.0;
        self.phys(
            SHELL_WIDTH + GAP + col * (w + GAP),
            TOP_BAR + row * (h + GAP),
            w,
            h,
        )
    }

    /// The whole area right of the shell: one pane for the origin probe.
    pub fn wide(&self) -> PhysRect {
        self.phys(
            SHELL_WIDTH + GAP,
            TOP_BAR,
            self.width - SHELL_WIDTH - GAP,
            self.height - TOP_BAR,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overlap(a: PhysRect, b: PhysRect) -> bool {
        a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
    }

    #[test]
    fn panes_fill_the_window_without_overlap() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let l = Layout {
                width: 1280.0,
                height: 760.0,
                scale,
            };
            let mut all = vec![l.shell()];
            all.extend((0..CHATS).map(|i| l.chat(i)));
            for (i, a) in all.iter().enumerate() {
                assert!(a.w > 200 && a.h > 200, "{a:?}");
                assert!(a.y >= (TOP_BAR * scale) as i32);
                assert!(a.x + a.w <= (1280.0 * scale).round() as i32 + 1);
                assert!(a.y + a.h <= (760.0 * scale).round() as i32 + 1);
                for b in &all[i + 1..] {
                    assert!(!overlap(*a, *b), "{a:?} {b:?} at {scale}");
                }
            }
        }
        let l = Layout {
            width: 1280.0,
            height: 760.0,
            scale: 1.0,
        };
        assert_eq!(
            l.shell(),
            PhysRect {
                x: 0,
                y: 40,
                w: 320,
                h: 720
            }
        );
        assert_eq!(
            l.chat(0),
            PhysRect {
                x: 322,
                y: 40,
                w: 318,
                h: 359
            }
        );
        assert_eq!(l.chat(5).x, l.chat(2).x);
        assert_eq!(l.chat(3).y, 401);
    }
}
