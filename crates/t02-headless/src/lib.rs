//! T-0.2 spike: the smallest views that answer "can GPUI view tests and render-to-image run
//! on GitHub-hosted runners of all three OSes?" (plan/10-testing.md §2.3 and §8).
//!
//! - [`Counter`] is for layer 1: view logic driven by keys, actions and clicks on GPUI's
//!   test platform.
//! - [`Probe`] is for layer 2 (a text dump of the drawn frame's element bounds) and
//!   layer 3 (a real offscreen image). Its colour swatches sit at fixed logical positions
//!   so the image test can sample known pixels.

use gpui::{
    App, Context, FocusHandle, InteractiveElement, IntoElement, KeyBinding, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Styled, Window, actions, div, prelude::FluentBuilder,
    px, rgb,
};

// The tests build their render context from it; re-exported so one dependency line serves both.
pub use gpui_platform;

actions!(t02, [Increment, Decrement, Reset]);

/// Key context name used by [`Counter`]'s bindings.
pub const COUNTER_CONTEXT: &str = "Counter";

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", Increment, Some(COUNTER_CONTEXT)),
        KeyBinding::new("down", Decrement, Some(COUNTER_CONTEXT)),
        KeyBinding::new("escape", Reset, Some(COUNTER_CONTEXT)),
    ]);
}

pub struct Counter {
    pub count: i32,
    pub focus: FocusHandle,
}

impl Counter {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            count: 0,
            focus: cx.focus_handle(),
        }
    }
}

impl Render for Counter {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .key_context(COUNTER_CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &Increment, _, cx| {
                this.count += 1;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &Decrement, _, cx| {
                this.count -= 1;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &Reset, _, cx| {
                this.count = 0;
                cx.notify();
            }))
            .size_full()
            .flex()
            .gap_2()
            .p_4()
            .child(
                div()
                    .debug_selector(|| "count".into())
                    .child(format!("count: {}", self.count)),
            )
            .child(
                div()
                    .id("plus")
                    .debug_selector(|| "plus".into())
                    .w(px(40.))
                    .h(px(24.))
                    .bg(rgb(0x30a46c))
                    .child("+")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.count += 1;
                        cx.notify();
                    })),
            )
    }
}

/// Background colour of [`Probe`]; the image test checks it in a corner.
pub const BG: u32 = 0x1e1f24;
pub const FG: u32 = 0xf2f2f2;
pub const SELECTED: u32 = 0x2b3a67;
/// Swatches: (colour, left, top) in logical pixels, each [`SWATCH`] wide and high.
pub const SWATCHES: [(u32, f32, f32); 3] = [
    (0xe5484d, 16., 240.),
    (0x30a46c, 64., 240.),
    (0x3e63dd, 112., 240.),
];
pub const SWATCH: f32 = 32.;
/// Logical size the tests draw [`Probe`] at.
pub const PROBE_SIZE: (f32, f32) = (480., 300.);

pub struct Probe {
    pub title: SharedString,
    pub items: Vec<SharedString>,
    pub selected: usize,
}

impl Probe {
    pub fn new() -> Self {
        Self {
            title: "Faustian v3 · T-0.2".into(),
            items: vec![
                "Sohbetler".into(),
                "Görevler".into(),
                "İzinler — çğıöşü".into(),
            ],
            selected: 1,
        }
    }
}

impl Default for Probe {
    fn default() -> Self {
        Self::new()
    }
}

impl Render for Probe {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self.selected;
        div()
            .relative()
            .size_full()
            .bg(rgb(BG))
            .text_color(rgb(FG))
            .flex()
            .flex_col()
            .p_4()
            .gap_2()
            .child(
                div()
                    .debug_selector(|| "title".into())
                    .text_xl()
                    .child(self.title.clone()),
            )
            .children(self.items.iter().enumerate().map(|(i, item)| {
                div()
                    .debug_selector(move || format!("item-{i}"))
                    .h(px(24.))
                    .px_2()
                    .rounded_sm()
                    .when(i == selected, |d| d.bg(rgb(SELECTED)))
                    .child(item.clone())
            }))
            .children(SWATCHES.iter().enumerate().map(|(i, &(color, left, top))| {
                div()
                    .debug_selector(move || format!("swatch-{i}"))
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .size(px(SWATCH))
                    .bg(rgb(color))
            }))
    }
}

fn close(a: [u8; 4], rgb: u32, tol: u8) -> bool {
    let want = [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8];
    (0..3).all(|i| a[i].abs_diff(want[i]) <= tol)
}

/// Pixel checks on a [`Probe`] frame rendered at `scale`: size, background, swatch centres,
/// and glyphs in the title row. Returns how many distinct colours the title row holds
/// (glyph anti-aliasing gives many; an empty row gives one).
pub fn check_probe_image(img: &image::RgbaImage, scale: f32) -> Result<usize, String> {
    let (w, h) = img.dimensions();
    let want = ((PROBE_SIZE.0 * scale) as u32, (PROBE_SIZE.1 * scale) as u32);
    if (w, h) != want {
        return Err(format!("size {w}x{h}, expected {}x{}", want.0, want.1));
    }
    let px_at = |x: f32, y: f32| img.get_pixel((x * scale) as u32, (y * scale) as u32).0;
    let corner = px_at(PROBE_SIZE.0 - 4., PROBE_SIZE.1 - 4.);
    if !close(corner, BG, 2) {
        return Err(format!("background {corner:?}, expected #{BG:06x}"));
    }
    for (color, left, top) in SWATCHES {
        let c = px_at(left + SWATCH / 2., top + SWATCH / 2.);
        if !close(c, color, 3) {
            return Err(format!("swatch {c:?}, expected #{color:06x}"));
        }
    }
    // Title row: padding is 16 px, text_xl line height is 28 px.
    let mut colours = std::collections::HashSet::new();
    for y in (16. * scale) as u32..(44. * scale) as u32 {
        for x in (16. * scale) as u32..(300. * scale) as u32 {
            colours.insert(img.get_pixel(x, y).0);
        }
    }
    if colours.len() <= 8 {
        return Err(format!("title row looks empty ({} colours)", colours.len()));
    }
    Ok(colours.len())
}

/// Selectors [`Probe`] tags, in dump order.
pub fn probe_selectors(items: usize) -> Vec<&'static str> {
    const ITEMS: [&str; 3] = ["item-0", "item-1", "item-2"];
    const SW: [&str; 3] = ["swatch-0", "swatch-1", "swatch-2"];
    let mut out = vec!["title"];
    out.extend(ITEMS.iter().take(items));
    out.extend(SW);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selectors_cover_every_tagged_element() {
        assert_eq!(
            probe_selectors(3),
            [
                "title", "item-0", "item-1", "item-2", "swatch-0", "swatch-1", "swatch-2"
            ]
        );
    }

    #[test]
    fn swatches_fit_inside_the_probe() {
        for (_, left, top) in SWATCHES {
            assert!(left + SWATCH <= PROBE_SIZE.0);
            assert!(top + SWATCH <= PROBE_SIZE.1);
        }
    }
}
