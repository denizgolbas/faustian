//! `faustian-ime-trial`: the manual typing trial. Opens a real window with the GPUI field,
//! shows 20 sentences one at a time and counts the errors, so a person can type them with the
//! system's own Turkish / Japanese / Chinese input method on macOS, Windows and Linux.
//!
//! **Needs the owner present**: it opens a focused window and reads real keyboard input.
//! It is never run by the automated checks. Usage:
//!   faustian-ime-trial --lang tr|ja|zh [--os-label macos|windows|linux] [--ime "Kotoeri"]
//! Press Return (with no composition open) to submit a sentence. At the end one JSON line
//! with the error counts goes to stdout and the app quits.

use gpui::{
    App, AppContext as _, Bounds, Context, Entity, Focusable, IntoElement, ParentElement, Render,
    Styled, Window, WindowBounds, WindowOptions, div, px, rgb, size,
};
use s11_ime::{
    corpus::{self, Sentence},
    field::{TextField, bind_keys},
    score::Trial,
};

struct TrialView {
    field: Entity<TextField>,
    sentences: Vec<Sentence>,
    index: usize,
    trial: Trial,
    lang: String,
    os: String,
    ime: String,
}

impl Render for TrialView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self
            .field
            .update(cx, |f, _| std::mem::take(&mut f.submitted))
        {
            let typed = self.field.read(cx).text().to_string();
            let expected = self.sentences[self.index].text.clone();
            self.trial.add(&expected, &typed);
            self.index += 1;
            self.field.update(cx, |f, cx| {
                f.model.clear();
                cx.notify();
            });
            if self.index == self.sentences.len() {
                println!(
                    "{{\"lang\":{:?},\"os\":{:?},\"ime\":{:?},\"sentences\":{},\"errors\":{},\"wrong_sentences\":{},\"not_exact\":{},\"chars\":{}}}",
                    self.lang,
                    self.os,
                    self.ime,
                    self.trial.sentences,
                    self.trial.errors,
                    self.trial.wrong_sentences,
                    self.trial.not_exact,
                    self.trial.chars
                );
                cx.quit();
            }
        }
        let focus = self.field.focus_handle(cx);
        if !focus.is_focused(window) {
            window.focus(&focus, cx);
        }
        let prompt = self
            .sentences
            .get(self.index)
            .map(|s| s.text.clone())
            .unwrap_or_default();
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .bg(rgb(0xf4f4f6))
            .text_color(rgb(0x111111))
            .child(format!(
                "{} {}/{}  errors so far: {}",
                self.lang,
                (self.index + 1).min(self.sentences.len()),
                self.sentences.len(),
                self.trial.errors
            ))
            .child(div().text_xl().child(prompt))
            .child(self.field.clone())
    }
}

fn main() {
    let mut lang = "tr".to_string();
    let mut os = std::env::consts::OS.to_string();
    let mut ime = String::from("unspecified");
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--lang" => lang = args.next().unwrap_or_default(),
            "--os-label" => os = args.next().unwrap_or_default(),
            "--ime" => ime = args.next().unwrap_or_default(),
            other => {
                eprintln!("unknown argument: {other}");
                std::process::exit(2);
            }
        }
    }
    let sentences = match lang.as_str() {
        "tr" => corpus::turkish(),
        "ja" => corpus::japanese(),
        "zh" => corpus::chinese(),
        other => {
            eprintln!("--lang must be tr, ja or zh, not {other}");
            std::process::exit(2);
        }
    };
    gpui_platform::application().run(move |cx: &mut App| {
        bind_keys(cx);
        let bounds = Bounds::centered(None, size(px(720.), px(200.)), cx);
        let opened = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |_, cx| {
                let field = cx.new(TextField::new);
                cx.new(|_| TrialView {
                    field,
                    sentences,
                    index: 0,
                    trial: Trial::default(),
                    lang,
                    os,
                    ime,
                })
            },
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
