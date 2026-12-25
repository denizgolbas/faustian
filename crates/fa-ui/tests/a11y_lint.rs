//! UI-1.1: a component without an accessible name or `test_id` turns the lint red.
//! Three levels: types (doc tests with `compile_fail`), specs (`a11y::lint`), and GPUI's own
//! tree dump of a headless window (`tree_lint`), plus a scan for raw interactive elements.

use fa_ui::{
    a11y::{Accessible, Name, Spec, TestId, Violation, lint},
    gpui_ui::{
        Badge, Banner, Button, ButtonVariant, Checkbox, IMPLEMENTED, IconButton, MenuItem, Meter,
        PENDING, StatusPill, Tab, TextField, Toggle, ak_role, locale, theme,
        tree_lint::{TreeViolation, label_of, lint_tree, numeric_value_of},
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

/// Raw elements, as someone who bypasses the components would write them. Each one is a planted
/// fault and must turn the tree lint red for the stated reason.
fn raw(plant: &str) -> gpui::AnyElement {
    use accesskit::Role as R;
    match plant {
        // the name is missing
        "no-name" => div()
            .id("t.button.raw")
            .role(R::Button)
            .accessibility_id("t.button.raw")
            .into_any_element(),
        // the id has two parts only
        "short-id" => div()
            .id("t.raw")
            .role(R::Button)
            .aria_label("Kısa kimlik")
            .into_any_element(),
        "bad-id" => div()
            .id("Raw")
            .role(R::Button)
            .aria_label("Kötü")
            .accessibility_id("Raw")
            .into_any_element(),
        // a toggle drawn as a button
        "toggle-as-button" => div()
            .id("t.toggle.raw")
            .role(R::Button)
            .aria_label("Bildirimler")
            .into_any_element(),
        // a tab that lost its role (GPUI itself refuses GenericContainer in debug builds)
        "tab-as-group" => div()
            .id("t.tab.raw")
            .role(R::Group)
            .aria_label("Genel")
            .into_any_element(),
        // roles the catalogue has no component for, nameless
        "menu-item" => div()
            .id("t.menu-item.raw")
            .role(R::MenuItem)
            .into_any_element(),
        "menu-item-checkbox" => div()
            .id("t.menu-item-checkbox.raw")
            .role(R::MenuItemCheckBox)
            .into_any_element(),
        "tree-item" => div()
            .id("t.tree-item.raw")
            .role(R::TreeItem)
            .into_any_element(),
        // static text delivered as a label
        "text-as-label" => div()
            .id("t.badge.raw")
            .role(R::Label)
            .aria_label("3")
            .into_any_element(),
        "empty-text" => div()
            .id("t.badge.raw")
            .role(R::Label)
            .aria_value("  ")
            .into_any_element(),
        // a clickable element without a role or an accessible id: GPUI makes no node for it
        "roleless-click" => div()
            .id("t.button.roleless")
            .on_click(|_, _, _| {})
            .into_any_element(),
        "duplicate" => Button::new(tid("t.button.a"), name("İkinci")).into_any_element(),
        other => panic!("unknown plant {other}"),
    }
}

struct Screen {
    plant: Option<&'static str>,
}

impl Render for Screen {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // The real components, rendered through their own `RenderOnce`.
        let mut root = div()
            .flex()
            .flex_col()
            .child(Button::new(tid("t.button.a"), name("Aç")))
            .child(IconButton::new(tid("t.icon-button.a"), name("Kapat"), "×"))
            .child(Toggle::new(tid("t.toggle.a"), name("Bildirimler"), true))
            .child(Checkbox::new(tid("t.checkbox.a"), name("Hatırla"), false))
            .child(TextField::new(
                tid("t.text-field.a"),
                name("Mesaj"),
                "merhaba",
            ))
            .child(Tab::new(tid("t.tab.a"), name("Genel"), true))
            .child(MenuItem::new(tid("t.menu-item.a"), name("Kopyala"), false))
            .child(Badge::new(tid("t.badge.a"), "3"))
            .child(StatusPill::new(tid("t.status-pill.a"), "Çalışıyor"))
            .child(Banner::new(tid("t.banner.a"), "Bağlantı kesildi"))
            .child(Meter::new(tid("t.meter.a"), name("Bağlam"), 0.4));
        if let Some(p) = self.plant {
            root = root.child(raw(p));
        }
        root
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

#[test]
fn every_catalogue_role_has_an_accesskit_role() {
    for c in COMPONENTS {
        // `None` (decoration) is the one name that maps to no role
        assert_eq!(
            ak_role(c.gpui_role).is_none(),
            c.gpui_role == "None",
            "{}",
            c.id
        );
    }
}

#[gpui::test]
fn every_real_component_is_green_in_the_gpui_tree_and_keeps_its_name(cx: &mut TestAppContext) {
    let json = tree_of(None, cx);
    assert_eq!(lint_tree(&json).unwrap(), vec![]);
    // each implemented component is in the tree, and the name it announces is the one it was given
    for (id, label) in [
        ("t.button.a", "Aç"),
        ("t.icon-button.a", "Kapat"),
        ("t.toggle.a", "Bildirimler"),
        ("t.checkbox.a", "Hatırla"),
        ("t.text-field.a", "Mesaj"),
        ("t.tab.a", "Genel"),
        ("t.menu-item.a", "Kopyala"),
        ("t.meter.a", "Bağlam"),
    ] {
        assert_eq!(label_of(&json, id).as_deref(), Some(label), "{id}");
    }
}

#[gpui::test]
fn a_meter_announces_its_numeric_value(cx: &mut TestAppContext) {
    let json = tree_of(None, cx);
    assert_eq!(numeric_value_of(&json, "t.meter.a"), Some(0.4));
}

#[gpui::test]
fn raw_elements_that_skip_the_rules_turn_the_tree_lint_red(cx: &mut TestAppContext) {
    type Check = fn(&TreeViolation) -> bool;
    let cases: [(&str, Check); 9] = [
        ("no-name", |v| matches!(v, TreeViolation::NoName { .. })),
        ("short-id", |v| matches!(v, TreeViolation::NoTestId { .. })),
        ("bad-id", |v| matches!(v, TreeViolation::NoTestId { .. })),
        ("toggle-as-button", |v| {
            matches!(v, TreeViolation::RoleMismatch { .. })
        }),
        ("tab-as-group", |v| {
            matches!(v, TreeViolation::RoleMismatch { .. })
        }),
        ("menu-item", |v| {
            matches!(v, TreeViolation::RoleMismatch { .. })
        }),
        ("menu-item-checkbox", |v| {
            matches!(v, TreeViolation::UnknownComponent { .. })
        }),
        ("tree-item", |v| {
            matches!(v, TreeViolation::UnknownComponent { .. })
        }),
        ("text-as-label", |v| {
            matches!(v, TreeViolation::StaticTextAsLabel { .. })
        }),
    ];
    for (plant, check) in cases {
        let v = lint_tree(&tree_of(Some(plant), cx)).unwrap();
        assert!(v.iter().any(check), "planted `{plant}` stayed green: {v:?}");
    }
    let v = lint_tree(&tree_of(Some("empty-text"), cx)).unwrap();
    assert!(
        v.iter().any(|v| matches!(v, TreeViolation::NoValue { .. })),
        "{v:?}"
    );
}

/// A clickable element without a role has no node in GPUI's tree, so no tree lint can see it;
/// the source scan (`a11y::scan_dir`) is what stops it. Both facts are pinned here.
#[gpui::test]
fn a_roleless_click_has_no_node_and_is_caught_by_the_source_scan(cx: &mut TestAppContext) {
    let json = tree_of(Some("roleless-click"), cx);
    assert!(
        !json.contains("t.button.roleless"),
        "GPUI now makes a node for it: the tree lint can check it"
    );
    assert!(
        !fa_ui::a11y::raw_interactive_hits(
            "div().id(\"t.button.roleless\").on_click(|_, _, _| {})"
        )
        .is_empty()
    );
}

/// GPUI itself refuses two nodes with the same id (debug builds), so a duplicate `test_id`
/// cannot get as far as the tree lint; the spec lint catches it earlier for screens that list specs.
#[gpui::test]
#[should_panic(expected = "Duplicate a11y node id")]
fn a_duplicate_test_id_stops_gpui_itself(cx: &mut TestAppContext) {
    tree_of(Some("duplicate"), cx);
}

#[test]
fn source_outside_the_components_has_no_raw_interactive_elements() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let hits = fa_ui::a11y::scan_dir(&dir, &["components.rs", "a11y.rs"]).unwrap();
    assert!(hits.is_empty(), "{hits:?}");
}

/// The theme the app starts with is the one the system asks for (neutral dark on a dark system),
/// not something pinned.
#[gpui::test]
fn the_gpui_init_follows_the_system_and_defaults_to_neutral_dark(cx: &mut TestAppContext) {
    cx.update(|cx| {
        theme::init(cx);
        let want = fa_ui::theme::resolve(
            fa_ui::theme::ThemeChoice::System,
            theme::system_of(cx.window_appearance(), false),
        );
        assert_eq!(theme::current(cx), want);
        assert_eq!(
            fa_ui::theme::resolve(
                fa_ui::theme::ThemeChoice::System,
                theme::system_of(gpui::WindowAppearance::Dark, false)
            ),
            faustian_tokens::ThemeId::Dark
        );
    });
}
