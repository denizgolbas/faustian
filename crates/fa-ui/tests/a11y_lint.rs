//! UI-1.1: a component without an accessible name or `test_id` turns the lint red.
//! Three levels: types (doc tests with `compile_fail`), specs (`a11y::lint`), and GPUI's own
//! tree dump of a headless window (`tree_lint`), plus a scan for raw interactive elements.

use fa_ui::{
    a11y::{Accessible, Name, Spec, TestId, Violation, lint},
    gpui_ui::{
        Badge, Banner, Button, ButtonVariant, Checkbox, IMPLEMENTED, IconButton, MenuItem, Meter,
        PENDING, StatusPill, Tab, TextField, Toggle, locale, theme,
        tree_lint::{TreeViolation, lint_tree},
    },
    i18n::Locale,
};
use faustian_tokens::COMPONENTS;
use gpui::{
    Context, IntoElement, ParentElement, Render, TestAppContext, Window, accesskit, div, prelude::*,
};

fn tid(s: &str) -> TestId {
    TestId::lit(s)
}
fn name(s: &str) -> Name {
    Name::lit(s)
}

/// One of every implemented component.
fn samples() -> Vec<Box<dyn Accessible>> {
    vec![
        Box::new(Button::new(tid("t.button.a"), name("Aç"))),
        Box::new(
            Button::new(tid("t.button-primary.a"), name("Gönder")).variant(ButtonVariant::Primary),
        ),
        Box::new(Button::new(tid("t.button-ghost.a"), name("Geç")).variant(ButtonVariant::Ghost)),
        Box::new(Button::new(tid("t.button-danger.a"), name("Sil")).variant(ButtonVariant::Danger)),
        Box::new(IconButton::new(tid("t.icon-button.a"), name("Kapat"), "×")),
        Box::new(Toggle::new(tid("t.toggle.a"), name("Bildirimler"), true)),
        Box::new(Checkbox::new(tid("t.checkbox.a"), name("Hatırla"), false)),
        Box::new(TextField::new(
            tid("t.text-field.a"),
            name("Mesaj"),
            "merhaba",
        )),
        Box::new(Tab::new(tid("t.tab.a"), name("Genel"), true)),
        Box::new(MenuItem::new(tid("t.menu-item.a"), name("Kopyala"), false)),
        Box::new(Badge::new(tid("t.badge.a"), "3")),
        Box::new(StatusPill::new(tid("t.status-pill.a"), "Çalışıyor")),
        Box::new(Banner::new(tid("t.banner.a"), "Bağlantı kesildi")),
        Box::new(Meter::new(tid("t.meter.a"), name("Bağlam"), 0.4)),
    ]
}

#[test]
fn every_catalogue_component_is_implemented_or_pending() {
    let mut all: Vec<&str> = IMPLEMENTED.iter().chain(PENDING).copied().collect();
    all.sort_unstable();
    let mut cat: Vec<&str> = COMPONENTS.iter().map(|c| c.id).collect();
    cat.sort_unstable();
    assert_eq!(all, cat, "IMPLEMENTED + PENDING must be the catalogue");
    let mut built: Vec<&str> = samples().iter().map(|s| s.spec().component).collect();
    built.sort_unstable();
    let mut imp = IMPLEMENTED.to_vec();
    imp.sort_unstable();
    assert_eq!(
        built, imp,
        "samples() must build every IMPLEMENTED component"
    );
}

#[test]
fn the_real_components_pass_the_spec_lint() {
    let specs: Vec<Spec> = samples().iter().map(|s| s.spec()).collect();
    assert_eq!(lint(&specs), vec![]);
}

#[test]
fn a_component_lying_about_its_role_or_text_delivery_is_red() {
    let mut specs: Vec<Spec> = samples().iter().map(|s| s.spec()).collect();
    specs[0].role = "link";
    specs[10].text_via = "label";
    let v = lint(&specs);
    assert!(
        v.iter()
            .any(|v| matches!(v, Violation::RoleMismatch { .. }))
    );
    assert!(
        v.iter()
            .any(|v| matches!(v, Violation::StaticTextAsLabel { .. }))
    );
}

#[test]
fn constructors_refuse_a_blank_name_and_a_bad_test_id() {
    assert!(Name::new("").is_err());
    assert!(TestId::new("button").is_err());
}

struct Screen {
    /// Deliberately broken raw elements, as someone bypassing the components would write them.
    plant: Option<&'static str>,
}

impl Render for Screen {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut root = div().flex().flex_col();
        // The real components, rendered through their own `RenderOnce`.
        root = root
            .child(Button::new(tid("t.button.a"), name("Aç")))
            .child(Toggle::new(tid("t.toggle.a"), name("Bildirimler"), true))
            .child(Badge::new(tid("t.badge.a"), "3"))
            .child(Meter::new(tid("t.meter.a"), name("Bağlam"), 0.4));
        match self.plant {
            Some("no-name") => root.child(
                div()
                    .id("t.button.raw")
                    .role(accesskit::Role::Button)
                    .accessibility_id("t.button.raw"),
            ),
            Some("short-id") => root.child(
                div()
                    .id("t.raw")
                    .role(accesskit::Role::Button)
                    .aria_label("Kısa kimlik"),
            ),
            Some("bad-id") => root.child(
                div()
                    .id("Raw")
                    .role(accesskit::Role::Button)
                    .aria_label("Kötü")
                    .accessibility_id("Raw"),
            ),
            Some("duplicate") => root.child(Button::new(tid("t.button.a"), name("İkinci"))),
            Some("empty-text") => root.child(
                div()
                    .id("t.badge.raw")
                    .role(accesskit::Role::Label)
                    .aria_value("  "),
            ),
            _ => root,
        }
    }
}

fn tree_of(plant: Option<&'static str>, cx: &mut TestAppContext) -> String {
    cx.update(|cx| {
        theme::init(cx);
        locale::init(Locale::Tr, cx);
    });
    let (_v, cx) = cx.add_window_view(|_, _| Screen { plant });
    cx.simulate_accessibility_activation();
    cx.update(|w, _| w.refresh());
    cx.run_until_parked();
    cx.update(|w, _| w.debug_a11y_tree_json())
        .expect("tree built after activation")
}

#[gpui::test]
fn a_screen_of_real_components_is_green_in_gpui_tree(cx: &mut TestAppContext) {
    let json = tree_of(None, cx);
    assert_eq!(lint_tree(&json).unwrap(), vec![]);
    // sanity: the dump really has our four nodes
    assert!(json.contains("t.toggle.a") && json.contains("Bildirimler"));
}

#[gpui::test]
fn raw_elements_that_skip_the_rules_turn_the_tree_lint_red(cx: &mut TestAppContext) {
    for (plant, check) in [
        (
            "no-name",
            (|v: &TreeViolation| matches!(v, TreeViolation::NoName { .. }))
                as fn(&TreeViolation) -> bool,
        ),
        ("short-id", |v| matches!(v, TreeViolation::NoTestId { .. })),
        ("bad-id", |v| matches!(v, TreeViolation::NoTestId { .. })),
        ("empty-text", |v| matches!(v, TreeViolation::NoValue { .. })),
    ] {
        let json = tree_of(Some(plant), cx);
        let v = lint_tree(&json).unwrap();
        assert!(v.iter().any(check), "planted `{plant}` stayed green: {v:?}");
    }
}

/// GPUI itself refuses two nodes with the same id (debug builds), so a duplicate `test_id`
/// cannot get as far as the tree lint; the spec lint catches it earlier for screens that list specs.
#[gpui::test]
#[should_panic(expected = "Duplicate a11y node id")]
fn a_duplicate_test_id_stops_gpui_itself(cx: &mut TestAppContext) {
    tree_of(Some("duplicate"), cx);
}

/// Interactive elements and roles belong in `components.rs`; anything else in `src/` that
/// wires a click or a role bypasses the name and test_id requirement.
fn raw_interactive_hits(source: &str) -> Vec<&'static str> {
    [
        ".on_click(",
        ".role(",
        ".on_a11y_action(",
        ".on_mouse_down(",
    ]
    .into_iter()
    .filter(|p| source.contains(p))
    .collect()
}

#[test]
fn source_outside_the_components_has_no_raw_interactive_elements() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut stack = vec![dir];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs")
                && p.file_name().unwrap() != "components.rs"
            {
                let src = std::fs::read_to_string(&p).unwrap();
                // doc comments and the scan's own patterns do not count
                let code: String = src
                    .lines()
                    .filter(|l| !l.trim_start().starts_with("//"))
                    .collect::<Vec<_>>()
                    .join("\n");
                assert_eq!(
                    raw_interactive_hits(&code),
                    Vec::<&str>::new(),
                    "{}",
                    p.display()
                );
            }
        }
    }
    // planted fault: the scan must see a raw clickable
    assert!(!raw_interactive_hits("div().id(\"x\").on_click(|_, _, _| {})").is_empty());
    assert!(!raw_interactive_hits("div().role(Role::Button)").is_empty());
}
