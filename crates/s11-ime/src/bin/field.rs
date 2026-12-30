//! `faustian-ime-field`: GPUI's own text field ([`TextField`]) alone in a window, the "gpui"
//! place of the IME and clipboard matrix at depth 0 (y78ybh D, UI-S1.8;
//! `crates/faustian-app/tests/ime.rs`). Real input methods type into it as into the islands'
//! boxes, and the clipboard's cells copy and paste through GPUI's own clipboard.
//!
//! **Opens a focused window and reads real keys**: only the matrix starts it, on a CI runner
//! that lets a window come to the front. It writes JSON lines on its standard output:
//!
//! * `{"ready": true}` once, when its window is open and the field has the focus;
//! * at each Pause key (no input method takes it, so it comes after every key before it):
//!   `{"text": .., "marked": .., "enter": ..}`: what the field holds, the composition still
//!   open in it (or null), and what Return submitted since the last Pause (or null). Then the
//!   field is emptied, as the islands' boxes are at their mark.
//!
//! Return with no composition open submits, as a chat's composer sends: the text is kept as
//! `enter` and the field emptied. Escape does nothing in the field. It ends when killed.

use gpui::{
    App, Bounds, Context, Entity, Focusable, KeyBinding, Window, WindowBounds, WindowOptions,
    actions, div, prelude::*, px, rgb, size,
};
use s11_ime::field::{TextField, bind_keys};

actions!(ime_field, [Mark]);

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
                let text = field.read(cx).text().to_string();
                this.enter = Some(text);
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

    fn mark(&mut self, _: &Mark, window: &mut Window, cx: &mut Context<Self>) {
        let (text, marked) = {
            let f = self.field.read(cx);
            (
                f.text().to_string(),
                f.model.marked_text().map(str::to_string),
            )
        };
        let line = serde_json::json!({"text": text, "marked": marked, "enter": self.enter.take()});
        println!("{line}");
        self.field.update(cx, |f, cx| {
            f.model.clear();
            cx.notify();
        });
        window.notify_text_input_changed(&self.field.focus_handle(cx));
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
            .size_full()
            .p_4()
            .bg(rgb(0xf4f4f6))
            .child(self.field.clone())
    }
}

fn main() {
    gpui_platform::application().run(move |cx: &mut App| {
        bind_keys(cx);
        cx.bind_keys([KeyBinding::new("pause", Mark, Some("ImeField"))]);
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
