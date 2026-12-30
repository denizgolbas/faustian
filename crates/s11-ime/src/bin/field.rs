//! `faustian-ime-field`: a test tool, GPUI's own text field ([`TextField`]) alone in a window,
//! the "gpui" place of the IME and clipboard matrix at depth 0 (y78ybh D, UI-S1.8;
//! `crates/faustian-app/tests/ime.rs`). Real input methods type into it as into the islands'
//! boxes, and the clipboard's cells copy and paste through GPUI's own clipboard.
//!
//! **Opens a focused window and reads real keys**: only the matrix starts it, on a CI runner
//! that lets a window come to the front. It writes JSON lines on its standard output:
//!
//! * `{"ready": true}` once, when its window is open and the field has the focus;
//! * at each Pause key: `{"text": .., "marked": .., "enter": ..}`: what the field holds, the
//!   composition still open in it (or null), and what Return submitted since the last Pause (or
//!   null). Then the field is emptied, as the islands' boxes are at their mark.
//! * at each Shift+Pause, the same line with nothing emptied or taken: the clipboard's cells
//!   copy and cut out of what a paste left (`peek`).
//!
//! The mark is the Pause key, as for the islands and the reference views: no input method
//! takes it, and GPUI gives it to the window as the key `pause` (X11: its keysym's name).
//!
//! Return with no composition open submits, as a chat's composer sends: the text is kept as
//! `enter` and the field emptied. Escape does nothing in the field. Copy, cut and paste (and
//! Shift+Insert) are this window's, not the field's: the clipboard's cells need them, and the
//! field itself stays as it is. It ends when killed.

use gpui::{
    App, Bounds, ClipboardItem, Context, Entity, Focusable, KeyBinding, Window, WindowBounds,
    WindowOptions, actions, div, prelude::*, px, rgb, size,
};
use s11_ime::field::{TextField, bind_keys};

actions!(ime_field, [Mark, Peek, Copy, Cut, Paste]);

#[cfg(target_os = "macos")]
const CLIPBOARD_KEYS: [(&str, Clip); 3] = [
    ("cmd-c", Clip::Copy),
    ("cmd-x", Clip::Cut),
    ("cmd-v", Clip::Paste),
];
// Shift+Insert pastes too, as in GTK's and Windows' own text boxes.
#[cfg(not(target_os = "macos"))]
const CLIPBOARD_KEYS: [(&str, Clip); 4] = [
    ("ctrl-c", Clip::Copy),
    ("ctrl-x", Clip::Cut),
    ("ctrl-v", Clip::Paste),
    ("shift-insert", Clip::Paste),
];

#[derive(Clone, Copy)]
enum Clip {
    Copy,
    Cut,
    Paste,
}

/// The field's keys, the mark's and the clipboard's.
fn bind(cx: &mut App) {
    bind_keys(cx);
    cx.bind_keys([
        KeyBinding::new("pause", Mark, Some("ImeField")),
        KeyBinding::new("shift-pause", Peek, Some("ImeField")),
    ]);
    for (key, what) in CLIPBOARD_KEYS {
        cx.bind_keys([match what {
            Clip::Copy => KeyBinding::new(key, Copy, Some("ImeField")),
            Clip::Cut => KeyBinding::new(key, Cut, Some("ImeField")),
            Clip::Paste => KeyBinding::new(key, Paste, Some("ImeField")),
        }]);
    }
}

struct FieldWindow {
    field: Entity<TextField>,
    /// What Return submitted since the last mark.
    enter: Option<String>,
    ready: bool,
}

impl FieldWindow {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = cx.new(TextField::new);
        // A submit is taken as soon as the field says it changed, before the next key.
        cx.observe_in(&field, window, |this, field, _, cx| {
            if field.update(cx, |f, _| std::mem::take(&mut f.submitted)) {
                this.enter = Some(field.read(cx).text().to_string());
                field.update(cx, |f, cx| {
                    f.model.clear();
                    cx.notify();
                });
            }
        })
        .detach();
        Self {
            field,
            enter: None,
            ready: false,
        }
    }

    /// The mark's line: what the field holds, its open composition, what Return submitted;
    /// the field emptied.
    fn take_mark(&mut self, window: &mut Window, cx: &mut Context<Self>) -> serde_json::Value {
        let line = self.peeked(cx);
        self.enter = None;
        self.edit(window, cx, |f| f.model.clear());
        line
    }

    /// The mark's line with the field and `enter` left as they are.
    fn peeked(&self, cx: &App) -> serde_json::Value {
        let f = self.field.read(cx);
        serde_json::json!({"text": f.text(), "marked": f.model.marked_text(),
            "enter": self.enter})
    }

    fn mark(&mut self, _: &Mark, window: &mut Window, cx: &mut Context<Self>) {
        let line = self.take_mark(window, cx);
        println!("{line}");
    }

    fn peek(&mut self, _: &Peek, _: &mut Window, cx: &mut Context<Self>) {
        println!("{}", self.peeked(cx));
    }

    /// The field's selection, none while a composition is open (the input method owns the
    /// keys then).
    fn selected(&self, cx: &App) -> Option<String> {
        let f = self.field.read(cx);
        let r = f.model.selection();
        (!f.model.is_composing() && r.start != r.end).then(|| f.text()[r].to_string())
    }

    fn edit(&self, window: &mut Window, cx: &mut Context<Self>, how: impl FnOnce(&mut TextField)) {
        self.field.update(cx, |f, cx| {
            how(f);
            cx.notify();
        });
        window.notify_text_input_changed(&self.field.focus_handle(cx));
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = self.selected(cx) {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = self.selected(cx) {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            self.edit(window, cx, |f| f.model.backspace());
        }
    }

    /// The clipboard's text in place of the selection; a clipboard with no text (a picture,
    /// files) leaves the field as it was.
    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if self.field.read(cx).model.is_composing() {
            return;
        }
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.edit(window, cx, |f| f.model.replace_text_in_range(None, &text));
        }
    }
}

impl Render for FieldWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focus = self.field.focus_handle(cx);
        if !focus.is_focused(window) {
            window.focus(&focus, cx);
            cx.notify();
        } else if !std::mem::replace(&mut self.ready, true) {
            println!("{}", serde_json::json!({"ready": true}));
        }
        div()
            .key_context("ImeField")
            .on_action(cx.listener(Self::mark))
            .on_action(cx.listener(Self::peek))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::paste))
            .size_full()
            .p_4()
            .bg(rgb(0xf4f4f6))
            .child(self.field.clone())
    }
}

fn main() {
    gpui_platform::application().run(move |cx: &mut App| {
        bind(cx);
        let bounds = Bounds::centered(None, size(px(640.), px(80.)), cx);
        let opened = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some("ime-field".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| FieldWindow::new(window, cx)),
        );
        cx.spawn(async move |cx| {
            if let Err(e) = opened.await {
                eprintln!("could not open the window: {e}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
    });
}

#[cfg(test)]
mod tests {
    //! The window on GPUI's headless test platform: no real window, no input method; the keys
    //! go through GPUI's own dispatch, as the matrix's go through the OS.
    use super::*;
    use gpui::{TestAppContext, VisualTestContext};
    use s11_ime::ime_sim::{ImeEvent, ImeSink as _};

    fn window(cx: &mut TestAppContext) -> (Entity<FieldWindow>, &mut VisualTestContext) {
        cx.update(bind);
        let (view, cx) = cx.add_window_view(FieldWindow::new);
        cx.run_until_parked();
        (view, cx)
    }

    fn mark(view: &Entity<FieldWindow>, cx: &mut VisualTestContext) -> serde_json::Value {
        view.update_in(cx, |w, window, cx| w.take_mark(window, cx))
    }

    /// Each mark says what the field held and what Return sent since the last one, and empties
    /// it; Return with a composition open is the input method's, not a send.
    #[gpui::test]
    fn the_mark_says_what_the_field_held_and_what_return_sent(cx: &mut TestAppContext) {
        let (view, cx) = window(cx);
        let field = view.read_with(cx, |w, _| w.field.clone());
        cx.simulate_input("merhaba");
        cx.simulate_keystrokes("enter");
        cx.simulate_input("dünya");
        let peek = view.read_with(cx, |w, cx| w.peeked(cx));
        assert_eq!(
            peek,
            serde_json::json!({"text": "dünya", "marked": null, "enter": "merhaba"})
        );
        assert_eq!(
            field.read_with(cx, |f, _| f.text().to_string()),
            "dünya",
            "a peek empties nothing"
        );
        assert_eq!(
            mark(&view, cx),
            serde_json::json!({"text": "dünya", "marked": null, "enter": "merhaba"})
        );
        assert_eq!(
            mark(&view, cx),
            serde_json::json!({"text": "", "marked": null, "enter": null})
        );
        let mut sink = s11_ime::field::FieldSink {
            field: field.clone(),
            cx,
        };
        sink.apply(&ImeEvent::Mark("きょう".into(), None));
        sink.cx.simulate_keystrokes("enter");
        assert_eq!(
            mark(&view, sink.cx),
            serde_json::json!({"text": "きょう", "marked": "きょう", "enter": null})
        );
    }

    /// A reading cancelled, as an input method says it (an empty preedit), leaves the field
    /// empty and nothing marked: the matrix's ja and zh `cancel` cells, red on X11, are not the
    /// field's.
    #[gpui::test]
    fn an_empty_preedit_takes_the_cancelled_reading_out(cx: &mut TestAppContext) {
        let (view, cx) = window(cx);
        let field = view.read_with(cx, |w, _| w.field.clone());
        let mut sink = s11_ime::field::FieldSink { field, cx };
        sink.apply(&ImeEvent::Mark("にほんご".into(), None));
        sink.apply(&ImeEvent::Mark(String::new(), None));
        assert_eq!(
            mark(&view, sink.cx),
            serde_json::json!({"text": "", "marked": null, "enter": null})
        );
    }

    /// Copy, cut and paste through GPUI's own clipboard: the selection out, the clipboard's
    /// text in its place; nothing while a composition is open.
    #[gpui::test]
    fn the_clipboard_keys_copy_cut_and_paste_through_gpuis_clipboard(cx: &mut TestAppContext) {
        let m = if cfg!(target_os = "macos") {
            "cmd"
        } else {
            "ctrl"
        };
        let keys = |k: &str| {
            k.split(' ')
                .map(|k| format!("{m}-{k}"))
                .collect::<Vec<_>>()
                .join(" ")
        };
        let (view, cx) = window(cx);
        let field = view.read_with(cx, |w, _| w.field.clone());
        let text = |cx: &mut VisualTestContext| field.read_with(cx, |f, _| f.text().to_string());
        let clip = |cx: &mut VisualTestContext| {
            cx.update(|_, cx| cx.read_from_clipboard().and_then(|i| i.text()))
        };
        cx.simulate_input("Iğdır'da çay");
        cx.simulate_keystrokes(&keys("a c"));
        assert_eq!(clip(cx).as_deref(), Some("Iğdır'da çay"));
        assert_eq!(text(cx), "Iğdır'da çay", "copy leaves the text");
        cx.simulate_keystrokes(&keys("a x"));
        assert_eq!(text(cx), "", "cut takes it out");
        cx.simulate_keystrokes(&keys("v v"));
        assert_eq!(text(cx), "Iğdır'da çayIğdır'da çay");
        cx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string("今日は".into())));
        cx.simulate_keystrokes(&keys("a v"));
        assert_eq!(text(cx), "今日は", "pasted over the selection");
        if !cfg!(target_os = "macos") {
            cx.simulate_keystrokes("shift-insert");
            assert_eq!(text(cx), "今日は今日は", "Shift+Insert pastes too");
        }
        let mut sink = s11_ime::field::FieldSink {
            field: field.clone(),
            cx,
        };
        sink.apply(&ImeEvent::Mark("きょう".into(), None));
        sink.cx.simulate_keystrokes(&keys("x v"));
        assert_eq!(
            field.read_with(&*sink.cx, |f, _| f.model.marked_text().map(str::to_string)),
            Some("きょう".into()),
            "the keys do nothing while composing"
        );
        assert_eq!(clip(sink.cx).as_deref(), Some("今日は"));
    }
}
