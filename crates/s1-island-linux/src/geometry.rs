//! Where the island's X window goes. GPUI lays out in logical pixels; an X11 child window is
//! placed in device pixels relative to its parent's top-left corner.

/// A rectangle in device pixels, relative to the parent window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhysRect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

/// Converts a logical rectangle to device pixels. The edges are rounded, not the size, so
/// neighbouring rectangles never overlap or leave a gap at a fractional scale. X cannot make
/// a 0×0 window, so the size is at least 1×1.
pub fn to_physical(x: f32, y: f32, w: f32, h: f32, scale: f32) -> PhysRect {
    let left = (x * scale).round() as i32;
    let top = (y * scale).round() as i32;
    let right = ((x + w) * scale).round() as i32;
    let bottom = ((y + h) * scale).round() as i32;
    PhysRect {
        x: left,
        y: top,
        w: (right - left).max(1) as u32,
        h: (bottom - top).max(1) as u32,
    }
}

/// Whether a size the page reports (CSS pixels and its `devicePixelRatio`) is the size of
/// `rect`. One device pixel of slack per side: the engine rounds CSS sizes.
pub fn page_matches(rect: PhysRect, css_w: f64, css_h: f64, dpr: f64) -> bool {
    let close = |css: f64, phys: u32| ((css * dpr).round() - f64::from(phys)).abs() <= 1.0;
    close(css_w, rect.w) && close(css_h, rect.h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_one_is_identity() {
        assert_eq!(
            to_physical(0.0, 40.0, 900.0, 560.0, 1.0),
            PhysRect {
                x: 0,
                y: 40,
                w: 900,
                h: 560
            }
        );
    }

    #[test]
    fn scale_two_doubles() {
        assert_eq!(
            to_physical(0.0, 40.0, 900.0, 560.0, 2.0),
            PhysRect {
                x: 0,
                y: 80,
                w: 1800,
                h: 1120
            }
        );
    }

    #[test]
    fn fractional_scale_keeps_edges_shared() {
        // Top bar 0..40 and island 40..601 at 1.25: the island starts where the bar ends.
        let bar = to_physical(0.0, 0.0, 333.0, 40.0, 1.25);
        let island = to_physical(0.0, 40.0, 333.0, 561.0, 1.25);
        assert_eq!(bar.y + bar.h as i32, island.y);
        assert_eq!(
            island.y + island.h as i32,
            (601.0_f32 * 1.25).round() as i32
        );
        assert_eq!(island.w, 416);
    }

    #[test]
    fn never_zero_sized() {
        let r = to_physical(10.0, 10.0, 0.0, 0.0, 1.0);
        assert_eq!((r.w, r.h), (1, 1));
    }

    #[test]
    fn page_size_matching_uses_dpr() {
        let rect = PhysRect {
            x: 0,
            y: 80,
            w: 1800,
            h: 1120,
        };
        assert!(page_matches(rect, 900.0, 560.0, 2.0));
        assert!(page_matches(rect, 1800.0, 1120.0, 1.0));
        assert!(!page_matches(rect, 900.0, 560.0, 1.0));
        assert!(page_matches(
            PhysRect {
                x: 0,
                y: 50,
                w: 416,
                h: 701
            },
            332.8,
            560.8,
            1.25
        ));
    }
}
