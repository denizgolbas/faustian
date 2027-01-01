//! The GPUI text field: a single-line field whose IME protocol is [`TextModel`].
//!
//! `TextField` implements `EntityInputHandler`, the trait every platform IME talks to, and
//! registers it from a `canvas` with `Window::handle_input`. Rendering draws the marked text
//! underlined and reports glyph bounds so the OS can place its candidate window.

use std::ops::Range;

use gpui::{
    App, Bounds, ClipboardEntry, ClipboardItem, Context, Entity, EntityInputHandler, FocusHandle,
    Focusable, IntoElement, KeyBinding, ParentElement, Pixels, Render, ShapedLine, SharedString,
    Styled, TextRun, UTF16Selection, UnderlineStyle, Window, actions, canvas, div, fill, point,
    prelude::*, px, rgb, size,
};

use crate::{ime_sim::ImeSink, model::TextModel};

actions!(
    s11_field,
    [Backspace, Delete, Left, Right, SelectAll, Submit]
);

#[cfg(target_os = "macos")]
const SELECT_ALL_KEY: &str = "cmd-a";
#[cfg(not(target_os = "macos"))]
const SELECT_ALL_KEY: &str = "ctrl-a";

/// Key bindings for the field. Characters never need a binding: they come through the input
/// handler (that is what makes the IME work).
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, Some("S11Field")),
        KeyBinding::new("delete", Delete, Some("S11Field")),
        KeyBinding::new("left", Left, Some("S11Field")),
        KeyBinding::new("right", Right, Some("S11Field")),
        KeyBinding::new(SELECT_ALL_KEY, SelectAll, Some("S11Field")),
        KeyBinding::new("enter", Submit, Some("S11Field")),
    ]);
}

/// The text a paste puts in a field: the clipboard's own text entries, and nothing else. A file
/// on the clipboard never becomes its path as text: GPUI's `ClipboardItem::text()` falls back to
/// the paths, glued with no separator, and on Windows (CF_HDROP) a copied file was pasted as its
/// path where the RichEdit control pastes nothing (run 52961924616). A file is an attachment,
/// taken only where attachments are (the islands), as in v2 (cd5cck). On macOS Finder puts a
/// copied file's name beside it as text; that name is pasted, as macOS's own fields paste it.
///
/// When the app's GPUI fields start reading the clipboard, this rule moves to the product crate
/// (cd5cck).
pub fn pasted_text(item: &ClipboardItem) -> Option<String> {
    let text: String = item
        .entries()
        .iter()
        .filter_map(|e| match e {
            ClipboardEntry::String(s) => Some(s.text().as_str()),
            _ => None,
        })
        .collect();
    (!text.is_empty()).then_some(text)
}

pub struct TextField {
    pub model: TextModel,
    focus: FocusHandle,
    last_layout: Option<ShapedLine>,
    last_bounds: Option<Bounds<Pixels>>,
    /// Set by `Submit` (Enter with no composition open); the trial window reads and clears it.
    pub submitted: bool,
    /// Where the input method's calls are noted, if anywhere: the field tool's trace
    /// (`src/bin/field.rs`, 6oc9ly).
    pub trace: Option<fn(String)>,
}

impl TextField {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            model: TextModel::new(),
            focus: cx.focus_handle(),
            last_layout: None,
            last_bounds: None,
            submitted: false,
            trace: None,
        }
    }

    fn traced(&self, what: impl FnOnce() -> String) {
        if let Some(note) = self.trace {
            note(what());
        }
    }

    pub fn text(&self) -> &str {
        self.model.text()
    }

    /// Bounds of the last painted frame's glyph run, for tests and the candidate window.
    pub fn last_bounds(&self) -> Option<Bounds<Pixels>> {
        self.last_bounds
    }

    fn changed(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        self.model.backspace();
        self.changed(window, cx);
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        self.model.delete_forward();
        self.changed(window, cx);
    }

    fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        self.model.move_left();
        self.changed(window, cx);
    }

    fn right(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>) {
        self.model.move_right();
        self.changed(window, cx);
    }

    fn select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        self.model.select_all();
        self.changed(window, cx);
    }

    fn submit(&mut self, _: &Submit, _: &mut Window, cx: &mut Context<Self>) {
        // The IME owns Return while a composition is open (it confirms the preedit).
        if !self.model.is_composing() {
            self.submitted = true;
            cx.notify();
        }
    }

    fn range_to_u8(&self, r: &Range<usize>) -> Range<usize> {
        self.model.range_to_utf8(r)
    }
}

impl Focusable for TextField {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl EntityInputHandler for TextField {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let (text, got) = self.model.text_for_range_utf16(range_utf16);
        *adjusted = Some(got);
        Some(text)
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.model.selected_range_utf16(),
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.model.marked_range_utf16()
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.traced(|| "unmark_text".into());
        self.model.unmark_text();
        self.changed(window, cx);
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.traced(|| format!("replace_text_in_range {range_utf16:?} {text:?}"));
        self.model.replace_text_in_range(range_utf16, text);
        self.changed(window, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.traced(|| {
            format!(
                "replace_and_mark_text_in_range {range_utf16:?} {new_text:?} {new_selected_range:?}"
            )
        });
        self.model
            .replace_and_mark_text_in_range(range_utf16, new_text, new_selected_range);
        self.changed(window, cx);
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.model.len_utf16())
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let r = self.range_to_u8(&range_utf16);
        self.model.set_selection(r);
        self.changed(window, cx);
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        element_bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let line = self.last_layout.as_ref()?;
        if line.text.as_ref() != self.model.text() {
            return None; // The layout is from an older frame; the OS will ask again.
        }
        let r = self.range_to_u8(&range_utf16);
        Some(Bounds::from_corners(
            point(
                element_bounds.left() + line.x_for_index(r.start),
                element_bounds.top(),
            ),
            point(
                element_bounds.left() + line.x_for_index(r.end),
                element_bounds.bottom(),
            ),
        ))
    }

    fn character_index_for_point(
        &mut self,
        pt: gpui::Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let local = self.last_bounds?.localize(&pt)?;
        let line = self.last_layout.as_ref()?;
        if line.text.as_ref() != self.model.text() {
            return None;
        }
        Some(self.model.utf16_of(line.closest_index_for_x(local.x)))
    }
}

/// The element: shapes the text (marked part underlined), registers the input handler and
/// paints the caret.
fn text_canvas(entity: Entity<TextField>) -> impl IntoElement {
    let for_paint = entity.clone();
    canvas(
        move |bounds, window, cx| {
            let f = entity.read(cx);
            let text: SharedString = f.model.text().to_string().into();
            let marked = f.model.marked_range_utf8();
            let style = window.text_style();
            let base = TextRun {
                len: text.len(),
                font: style.font(),
                color: style.color,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let runs: Vec<TextRun> = match marked {
                Some(m) => [
                    TextRun {
                        len: m.start,
                        ..base.clone()
                    },
                    TextRun {
                        len: m.end - m.start,
                        underline: Some(UnderlineStyle {
                            color: Some(style.color),
                            thickness: px(1.0),
                            wavy: false,
                        }),
                        ..base.clone()
                    },
                    TextRun {
                        len: text.len() - m.end,
                        ..base
                    },
                ]
                .into_iter()
                .filter(|r| r.len > 0)
                .collect(),
                None => vec![base],
            };
            let font_size = style.font_size.to_pixels(window.rem_size());
            let caret_at = f.model.selection().end;
            let line = if text.is_empty() {
                None
            } else {
                Some(
                    window
                        .text_system()
                        .shape_line(text, font_size, &runs, None),
                )
            };
            let caret_x = line.as_ref().map_or(px(0.), |l| l.x_for_index(caret_at));
            let _ = bounds;
            (line, caret_x)
        },
        move |bounds, (line, caret_x), window, cx| {
            let focus = for_paint.read(cx).focus.clone();
            window.handle_input(
                &focus,
                gpui::ElementInputHandler::new(bounds, for_paint.clone()),
                cx,
            );
            if let Some(line) = &line {
                line.paint(
                    bounds.origin,
                    window.line_height(),
                    gpui::TextAlign::Left,
                    None,
                    window,
                    cx,
                )
                .ok();
            }
            if focus.is_focused(window) {
                window.paint_quad(fill(
                    Bounds::new(
                        point(bounds.left() + caret_x, bounds.top()),
                        size(px(1.5), bounds.size.height),
                    ),
                    rgb(0x3e63dd),
                ));
            }
            for_paint.update(cx, |f, _| {
                f.last_layout = line;
                f.last_bounds = Some(bounds);
            });
        },
    )
    .size_full()
}

impl Render for TextField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _ = window;
        div()
            .key_context("S11Field")
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::submit))
            .w_full()
            .h(px(28.))
            .px_2()
            .bg(rgb(0xffffff))
            .text_color(rgb(0x111111))
            .child(text_canvas(cx.entity()))
    }
}

/// A [`TextField`] driven through the same trait calls the platform makes, so the harness's
/// `ImeSink` exercises the GPUI field and not only the model.
pub struct FieldSink<'a> {
    pub field: Entity<TextField>,
    pub cx: &'a mut gpui::VisualTestContext,
}

impl ImeSink for FieldSink<'_> {
    fn apply(&mut self, event: &crate::ime_sim::ImeEvent) {
        use crate::ime_sim::ImeEvent::*;
        let field = self.field.clone();
        self.cx.update(|window, cx| {
            field.update(cx, |f, cx| match event {
                Commit(t) => f.replace_text_in_range(None, t, window, cx),
                Mark(t, sel) => f.replace_and_mark_text_in_range(None, t, sel.clone(), window, cx),
                Unmark => f.unmark_text(window, cx),
                Backspace => f.backspace(&super::field::Backspace, window, cx),
            })
        });
        self.cx.run_until_parked();
    }

    fn text(&self) -> String {
        self.field.read_with(&*self.cx, |f, _| f.text().to_string())
    }

    fn reset(&mut self) {
        let field = self.field.clone();
        self.cx.update(|_, cx| {
            field.update(cx, |f, cx| {
                f.model.clear();
                cx.notify();
            })
        });
    }
}

#[cfg(test)]
mod tests {
    use super::pasted_text;
    use gpui::{ClipboardEntry, ClipboardItem, ExternalPaths};
    use std::path::PathBuf;

    fn files(paths: &[&str]) -> ClipboardEntry {
        ClipboardEntry::ExternalPaths(ExternalPaths(
            paths.iter().map(PathBuf::from).collect::<Vec<_>>().into(),
        ))
    }

    #[test]
    fn a_copied_file_pastes_no_text() {
        let item = ClipboardItem {
            entries: vec![files(&[r"D:\a\_temp\yapıştırılan.txt"])],
        };
        assert_eq!(pasted_text(&item), None, "GPUI's text() gives the path");
    }

    #[test]
    fn copied_files_paste_no_text_nor_their_paths_glued() {
        let item = ClipboardItem {
            entries: vec![files(&["/tmp/bir.txt", "/tmp/iki.txt"])],
        };
        assert_eq!(pasted_text(&item), None, "GPUI's text() gives both, glued");
    }

    #[test]
    fn the_text_beside_a_file_is_pasted() {
        // macOS: Finder puts the copied file's name as text beside its path.
        let item = ClipboardItem {
            entries: vec![
                files(&["/Users/u/yapıştırılan.txt"]),
                "yapıştırılan.txt".to_string().into(),
            ],
        };
        assert_eq!(pasted_text(&item).as_deref(), Some("yapıştırılan.txt"));
    }

    #[test]
    fn text_is_pasted_as_it_is() {
        let item = ClipboardItem::new_string("İstanbul'da hava çok güzel.".into());
        assert_eq!(
            pasted_text(&item).as_deref(),
            Some("İstanbul'da hava çok güzel.")
        );
    }
}
