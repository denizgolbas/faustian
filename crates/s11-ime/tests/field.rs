//! The GPUI text field on GPUI's headless test platform: no window is created, nothing can
//! take focus. The platform IME is replaced by `ime_sim`, which calls the same
//! `EntityInputHandler` methods the macOS, Windows and Linux backends call.

use gpui::{Entity, Focusable, TestAppContext, VisualTestContext};
use s11_ime::{
    ALL_LANGUAGES, Language,
    field::{FieldSink, TextField, bind_keys},
    ime_sim::{ImeEvent, ImeSink, PROFILES, Profile, TurkishKeys},
    run_trial,
};

fn field(cx: &mut TestAppContext) -> (Entity<TextField>, &mut VisualTestContext) {
    cx.update(bind_keys);
    let (field, cx) = cx.add_window_view(|_, cx| TextField::new(cx));
    cx.update(|window, cx| {
        let focus = field.focus_handle(cx);
        window.focus(&focus, cx);
    });
    cx.run_until_parked();
    (field, cx)
}

#[gpui::test]
fn plain_keys_reach_the_field_through_the_input_handler(cx: &mut TestAppContext) {
    let (field, cx) = field(cx);
    cx.simulate_input("abc");
    assert_eq!(field.read_with(cx, |f, _| f.text().to_string()), "abc");
}

#[gpui::test]
fn turkish_letters_typed_as_keys(cx: &mut TestAppContext) {
    let (field, cx) = field(cx);
    cx.simulate_input("çğıİöşü");
    assert_eq!(field.read_with(cx, |f, _| f.text().to_string()), "çğıİöşü");
}

#[gpui::test]
fn backspace_binding_deletes_one_grapheme(cx: &mut TestAppContext) {
    let (field, cx) = field(cx);
    let mut sink = FieldSink {
        field: field.clone(),
        cx,
    };
    sink.apply(&ImeEvent::Commit("dag\u{306}".into())); // ğ typed as g + combining breve
    sink.cx.simulate_keystrokes("backspace");
    assert_eq!(
        field.read_with(&*sink.cx, |f, _| f.text().to_string()),
        "da"
    );
}

#[gpui::test]
fn return_does_not_submit_while_composing(cx: &mut TestAppContext) {
    let (field, cx) = field(cx);
    let mut sink = FieldSink {
        field: field.clone(),
        cx,
    };
    sink.apply(&ImeEvent::Mark("きょう".into(), None));
    sink.cx.simulate_keystrokes("enter");
    assert!(!field.read_with(&*sink.cx, |f, _| f.submitted));
    sink.apply(&ImeEvent::Commit("今日".into()));
    sink.cx.simulate_keystrokes("enter");
    assert!(field.read_with(&*sink.cx, |f, _| f.submitted));
}

#[gpui::test]
fn marked_text_is_reported_in_utf16(cx: &mut TestAppContext) {
    let (field, cx) = field(cx);
    let mut sink = FieldSink {
        field: field.clone(),
        cx,
    };
    sink.apply(&ImeEvent::Commit("a𠮷".into()));
    sink.apply(&ImeEvent::Mark("よし".into(), Some(2..2)));
    let (marked, sel, len) = field.update_in(&mut *sink.cx, |f, window, cx| {
        use gpui::EntityInputHandler as _;
        (
            f.marked_text_range(window, cx),
            f.selected_text_range(false, window, cx).map(|s| s.range),
            f.text_length_utf16(window, cx),
        )
    });
    assert_eq!(marked, Some(3..5)); // 'a' = 1 unit, 𠮷 = 2 units
    assert_eq!(sel, Some(5..5));
    assert_eq!(len, Some(5));
}

#[gpui::test]
fn the_field_gives_the_os_a_place_for_the_candidate_window(cx: &mut TestAppContext) {
    let (field, cx) = field(cx);
    let mut sink = FieldSink {
        field: field.clone(),
        cx,
    };
    sink.apply(&ImeEvent::Mark("nihao".into(), None));
    sink.cx.update(|window, _| window.refresh());
    sink.cx.run_until_parked();
    let bounds = field.update_in(&mut *sink.cx, |f, window, cx| {
        use gpui::EntityInputHandler as _;
        let element = f.last_bounds()?;
        f.bounds_for_range(0..5, element, window, cx)
    });
    // The headless platform has no real fonts, so only the shape of the answer is checked.
    let b = bounds.expect("bounds_for_range answered");
    assert!(b.size.width >= gpui::px(0.));
}

#[gpui::test]
fn trials_through_the_gpui_field_have_no_errors(cx: &mut TestAppContext) {
    let (field, cx) = field(cx);
    let mut sink = FieldSink { field, cx };
    for profile in PROFILES {
        for language in ALL_LANGUAGES {
            let t = run_trial(&mut sink, language, profile, true);
            assert_eq!(
                t.errors,
                0,
                "{profile:?} {} through the GPUI field: {t:?}",
                language.label()
            );
            assert_eq!(t.sentences, 20);
        }
    }
    let _ = (Profile::MacOs, Language::Japanese, TurkishKeys::Direct);
}

/// The clipboard's keys: GPUI's own clipboard, the selection copied or cut out and the
/// clipboard's text put in its place; nothing while a composition is open (the input method
/// owns the keys then). The matrix (`faustian-app/tests/ime.rs`) does the same through X11.
#[gpui::test]
fn the_clipboard_keys_copy_cut_and_paste_through_gpuis_clipboard(cx: &mut TestAppContext) {
    let (mod_, all) = if cfg!(target_os = "macos") {
        ("cmd", "cmd-a")
    } else {
        ("ctrl", "ctrl-a")
    };
    let key = |k: &str| format!("{mod_}-{k}");
    let (field, cx) = field(cx);
    let text = |cx: &mut VisualTestContext| field.read_with(cx, |f, _| f.text().to_string());
    let clip = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| cx.read_from_clipboard().and_then(|i| i.text()))
    };
    cx.simulate_input("Iğdır'da çay");
    cx.simulate_keystrokes(&format!("{all} {}", key("c")));
    assert_eq!(clip(cx).as_deref(), Some("Iğdır'da çay"));
    assert_eq!(text(cx), "Iğdır'da çay", "copy leaves the text");
    cx.simulate_keystrokes(&format!("{all} {}", key("x")));
    assert_eq!(text(cx), "", "cut takes it out");
    assert_eq!(clip(cx).as_deref(), Some("Iğdır'da çay"));
    cx.simulate_keystrokes(&format!("{} {}", key("v"), key("v")));
    assert_eq!(text(cx), "Iğdır'da çayIğdır'da çay");
    // Pasted over a selection, it takes its place.
    cx.update(|_, cx| cx.write_to_clipboard(gpui::ClipboardItem::new_string("今日は".into())));
    cx.simulate_keystrokes(&format!("{all} {}", key("v")));
    assert_eq!(text(cx), "今日は");
    if !cfg!(target_os = "macos") {
        cx.simulate_keystrokes("shift-insert");
        assert_eq!(text(cx), "今日は今日は", "Shift+Insert pastes too");
    }
    // While a composition is open, the keys do nothing to the text or the clipboard.
    let mut sink = FieldSink {
        field: field.clone(),
        cx,
    };
    sink.apply(&ImeEvent::Mark("きょう".into(), None));
    sink.cx
        .simulate_keystrokes(&format!("{} {}", key("x"), key("v")));
    assert_eq!(
        field.read_with(&*sink.cx, |f, _| f.model.marked_text().map(str::to_string)),
        Some("きょう".into())
    );
    assert_eq!(
        sink.cx
            .update(|_, cx| cx.read_from_clipboard().and_then(|i| i.text()))
            .as_deref(),
        Some("今日は")
    );
}
