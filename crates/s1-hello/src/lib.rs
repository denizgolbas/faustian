//! S1.1 spike: the smallest GPUI app that proves the pinned version opens a window and
//! draws a frame on all six release targets. Kept separate from `main.rs` so the
//! argument parsing and the view can be tested without a display.

use std::{path::PathBuf, time::Duration};

use gpui::{Context, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, rgb};

/// The exact GPUI release this workspace is pinned to (see the root `Cargo.toml`).
pub const GPUI_VERSION: &str = "0.3.0";

/// Rust target this binary was built for, e.g. `aarch64-apple-darwin`.
pub fn target_label() -> String {
    format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS)
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Args {
    /// Write the first rendered frame here as PNG, then quit.
    pub screenshot: Option<PathBuf>,
    /// Open the window without showing or focusing it (local checks on a desk machine).
    pub hidden: bool,
    /// Quit after this long even if nothing else happened.
    pub exit_after: Option<Duration>,
}

/// A hidden window can't be closed by hand, so without `--exit-after-ms` it quits after this.
pub const HIDDEN_DEFAULT_EXIT: Duration = Duration::from_secs(30);

impl Args {
    /// The quit timer to arm: the explicit one, or [`HIDDEN_DEFAULT_EXIT`] in hidden mode.
    pub fn effective_exit_after(&self) -> Option<Duration> {
        self.exit_after
            .or(self.hidden.then_some(HIDDEN_DEFAULT_EXIT))
    }
}

pub fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let mut out = Args::default();
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--screenshot" => {
                let path = it.next().ok_or("--screenshot needs a path")?;
                out.screenshot = Some(PathBuf::from(path));
            }
            "--hidden" => out.hidden = true,
            "--exit-after-ms" => {
                let ms = it.next().ok_or("--exit-after-ms needs a number")?;
                let ms: u64 = ms
                    .parse()
                    .map_err(|_| format!("bad --exit-after-ms: {ms}"))?;
                out.exit_after = Some(Duration::from_millis(ms));
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(out)
}

pub struct HelloView {
    pub target: SharedString,
}

impl HelloView {
    pub fn new() -> Self {
        Self {
            target: target_label().into(),
        }
    }

    pub fn lines(&self) -> [SharedString; 2] {
        [
            "Merhaba, Faustian v3".into(),
            format!("gpui {GPUI_VERSION} · {}", self.target).into(),
        ]
    }
}

impl Default for HelloView {
    fn default() -> Self {
        Self::new()
    }
}

impl Render for HelloView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let [title, detail] = self.lines();
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .justify_center()
            .items_center()
            .bg(rgb(0x1e1f24))
            .text_color(rgb(0xf2f2f2))
            .child(div().text_2xl().child(title))
            .child(div().text_sm().text_color(rgb(0xa0a4ad)).child(detail))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(div().size_8().rounded_md().bg(rgb(0xe5484d)))
                    .child(div().size_8().rounded_md().bg(rgb(0x30a46c)))
                    .child(div().size_8().rounded_md().bg(rgb(0x3e63dd))),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn parses_all_flags() {
        let a = parse_args(s(&[
            "--screenshot",
            "out.png",
            "--hidden",
            "--exit-after-ms",
            "1500",
        ]))
        .unwrap();
        assert_eq!(a.screenshot, Some(PathBuf::from("out.png")));
        assert!(a.hidden);
        assert_eq!(a.exit_after, Some(Duration::from_millis(1500)));
    }

    #[test]
    fn no_flags_is_a_plain_window() {
        assert_eq!(parse_args(Vec::<String>::new()).unwrap(), Args::default());
    }

    #[test]
    fn rejects_bad_input() {
        assert!(parse_args(s(&["--screenshot"])).is_err());
        assert!(parse_args(s(&["--exit-after-ms", "soon"])).is_err());
        assert!(parse_args(s(&["--nope"])).is_err());
    }

    #[test]
    fn hidden_window_always_has_an_exit_timer() {
        let hidden = parse_args(s(&["--hidden"])).unwrap();
        assert_eq!(hidden.effective_exit_after(), Some(HIDDEN_DEFAULT_EXIT));
        let explicit = parse_args(s(&["--hidden", "--exit-after-ms", "500"])).unwrap();
        assert_eq!(
            explicit.effective_exit_after(),
            Some(Duration::from_millis(500))
        );
        assert_eq!(
            parse_args(Vec::<String>::new())
                .unwrap()
                .effective_exit_after(),
            None
        );
    }

    #[test]
    fn view_names_version_and_target() {
        let [title, detail] = HelloView::new().lines();
        assert_eq!(title.as_ref(), "Merhaba, Faustian v3");
        assert!(detail.contains(GPUI_VERSION));
        assert!(detail.contains(std::env::consts::OS));
    }
}
