//! Components. Each constructor takes the `test_id` and (where the catalogue wants one) the
//! accessible name, so leaving them out is a compile error; the values themselves are checked
//! by [`TestId`] and [`Name`]. Every component reports a [`Spec`] for the lint.
//!
//! Role, name source and text delivery follow `design/components.md` (spike zna5th): controls
//! take their name from the visible text through `aria_label`; static text goes to AccessKit as
//! the *value*, never as a label.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, ElementId, IntoElement, ParentElement, RenderOnce, SharedString,
    Styled, Window, accesskit, div, prelude::*, px,
};

use super::{color, theme};
use faustian_tokens::{COMPONENTS, Component};

use crate::a11y::{Accessible, Name, Spec, TestId};

type Click = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Catalogue ids this crate implements. Every other id of `faustian_tokens::COMPONENTS` is in
/// [`PENDING`]; a test makes sure the two lists together are the whole catalogue.
pub const IMPLEMENTED: &[&str] = &[
    "button",
    "button-primary",
    "button-ghost",
    "button-danger",
    "icon-button",
    "toggle",
    "checkbox",
    "text-field",
    "tab",
    "menu-item",
    "badge",
    "status-pill",
    "banner",
    "meter",
];

/// Catalogue components that have no Rust implementation yet (later items of plan/13).
pub const PENDING: &[&str] = &[
    "chip-toggle",
    "segmented",
    "select",
    "radio",
    "option-card",
    "nav-item",
    "chat-row",
    "list-row",
    "kbd",
    "tag",
    "avatar",
    "permission-card",
];

/// The catalogue entry of a component id. The ids written in this file are checked against the
/// catalogue by the `every_catalogue_component_is_implemented_or_pending` test.
fn comp(id: &str) -> &'static Component {
    COMPONENTS
        .iter()
        .find(|c| c.id == id)
        .unwrap_or_else(|| panic!("`{id}` is not in the component catalogue"))
}

/// The AccessKit role for a catalogue `gpui.role` name. This is the only place the names are
/// mapped; `every_catalogue_role_has_an_accesskit_role` makes sure none is missing.
pub fn ak_role(gpui_role: &str) -> Option<accesskit::Role> {
    use accesskit::Role as R;
    Some(match gpui_role {
        "Button" => R::Button,
        "Switch" => R::Switch,
        "CheckBox" => R::CheckBox,
        "RadioButton" => R::RadioButton,
        "RadioGroup" => R::RadioGroup,
        "TextInput" => R::TextInput,
        "Tab" => R::Tab,
        "ListBoxOption" => R::ListBoxOption,
        "Label" => R::Label,
        "Meter" => R::Meter,
        "Group" => R::Group,
        "None" => return None,
        other => panic!("catalogue role `{other}` has no AccessKit mapping in ak_role"),
    })
}

/// What a component reports to the lint: role, name and text delivery all come from the
/// catalogue entry, not from literals in the component.
fn spec(component: &'static str, id: &TestId, name: Option<&str>) -> Spec {
    let c = comp(component);
    Spec {
        component: c.id,
        role: c.role,
        test_id: Some(id.as_str().to_string()),
        name: name.map(str::to_string),
        text_via: c.gpui_text,
    }
}

fn eid(id: &TestId) -> ElementId {
    ElementId::Name(SharedString::from(id.as_str().to_string()))
}

/// The base of every component: element id, author id, the AccessKit role and the text
/// delivery (`label` or `value`) of its catalogue entry.
fn base(component: &str, id: &TestId, text: &str) -> gpui::Stateful<gpui::Div> {
    let c = comp(component);
    let mut d = div().id(eid(id)).accessibility_id(id.as_str().to_string());
    if let Some(role) = ak_role(c.gpui_role) {
        d = d.role(role);
    }
    match c.gpui_text {
        "value" => d.aria_value(text.to_string()),
        "label" => d.aria_label(text.to_string()),
        _ => d,
    }
}

/// `base` plus the click wiring (not when disabled).
fn control(
    component: &str,
    id: &TestId,
    name: &Name,
    disabled: bool,
    on_click: Option<Click>,
) -> gpui::Stateful<gpui::Div> {
    let mut d = base(component, id, name.as_str());
    if !disabled && let Some(f) = on_click {
        d = d.cursor_pointer().on_click(move |e, w, cx| f(e, w, cx));
    }
    d
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonVariant {
    Normal,
    Primary,
    Ghost,
    Danger,
}

impl ButtonVariant {
    const fn catalogue_id(self) -> &'static str {
        match self {
            Self::Normal => "button",
            Self::Primary => "button-primary",
            Self::Ghost => "button-ghost",
            Self::Danger => "button-danger",
        }
    }
}

#[derive(IntoElement)]
pub struct Button {
    test_id: TestId,
    name: Name,
    variant: ButtonVariant,
    disabled: bool,
    on_click: Option<Click>,
}

impl Button {
    pub fn new(test_id: TestId, name: Name) -> Self {
        Self {
            test_id,
            name,
            variant: ButtonVariant::Normal,
            disabled: false,
            on_click: None,
        }
    }

    pub fn variant(mut self, v: ButtonVariant) -> Self {
        self.variant = v;
        self
    }

    pub fn disabled(mut self, d: bool) -> Self {
        self.disabled = d;
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

impl Accessible for Button {
    fn spec(&self) -> Spec {
        spec(
            self.variant.catalogue_id(),
            &self.test_id,
            Some(self.name.as_str()),
        )
    }
}

impl RenderOnce for Button {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = theme::palette(cx);
        let (bg, fg) = match self.variant {
            ButtonVariant::Normal => (p.bg_3, p.tx_1),
            ButtonVariant::Primary => (p.ember, p.ember_on),
            ButtonVariant::Ghost => (p.bg_1, p.tx_2),
            ButtonVariant::Danger => (p.bg_3, p.err),
        };
        let fg = if self.disabled { p.tx_3 } else { fg };
        control(
            self.variant.catalogue_id(),
            &self.test_id,
            &self.name,
            self.disabled,
            self.on_click,
        )
        .h(px(faustian_tokens::size::CONTROL))
        .px(px(faustian_tokens::space::S4))
        .rounded(px(faustian_tokens::radius::MD))
        .bg(color(bg))
        .text_color(color(fg))
        .child(self.name.as_str().to_string())
    }
}

#[derive(IntoElement)]
pub struct IconButton {
    test_id: TestId,
    name: Name,
    glyph: SharedString,
    on_click: Option<Click>,
}

impl IconButton {
    /// The name is the only text a screen reader gets, so it is required; `glyph` is drawn.
    pub fn new(test_id: TestId, name: Name, glyph: impl Into<SharedString>) -> Self {
        Self {
            test_id,
            name,
            glyph: glyph.into(),
            on_click: None,
        }
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

impl Accessible for IconButton {
    fn spec(&self) -> Spec {
        spec("icon-button", &self.test_id, Some(self.name.as_str()))
    }
}

impl RenderOnce for IconButton {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = theme::palette(cx);
        control(
            "icon-button",
            &self.test_id,
            &self.name,
            false,
            self.on_click,
        )
        .size(px(faustian_tokens::size::CONTROL))
        .rounded(px(faustian_tokens::radius::MD))
        .text_color(color(p.tx_2))
        .child(self.glyph)
    }
}

macro_rules! two_state {
    ($ty:ident, $cid:literal, $doc:literal) => {
        #[doc = $doc]
        #[derive(IntoElement)]
        pub struct $ty {
            test_id: TestId,
            name: Name,
            on: bool,
            on_click: Option<Click>,
        }

        impl $ty {
            pub fn new(test_id: TestId, name: Name, on: bool) -> Self {
                Self {
                    test_id,
                    name,
                    on,
                    on_click: None,
                }
            }

            pub fn on_click(
                mut self,
                f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
            ) -> Self {
                self.on_click = Some(Rc::new(f));
                self
            }
        }

        impl Accessible for $ty {
            fn spec(&self) -> Spec {
                spec($cid, &self.test_id, Some(self.name.as_str()))
            }
        }

        impl RenderOnce for $ty {
            fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
                let p = theme::palette(cx);
                let toggled = if self.on {
                    accesskit::Toggled::True
                } else {
                    accesskit::Toggled::False
                };
                control($cid, &self.test_id, &self.name, false, self.on_click)
                    .aria_toggled(toggled)
                    .h(px(faustian_tokens::size::CONTROL_SM))
                    .px(px(faustian_tokens::space::S3))
                    .rounded(px(faustian_tokens::radius::SM))
                    .bg(color(if self.on { p.ember_soft } else { p.bg_3 }))
                    .text_color(color(p.tx_1))
                    .child(self.name.as_str().to_string())
            }
        }
    };
}

two_state!(Toggle, "toggle", "On/off switch (`aria-label` is its name)");
two_state!(Checkbox, "checkbox", "Check box.");

#[derive(IntoElement)]
pub struct TextField {
    test_id: TestId,
    name: Name,
    value: SharedString,
}

impl TextField {
    pub fn new(test_id: TestId, name: Name, value: impl Into<SharedString>) -> Self {
        Self {
            test_id,
            name,
            value: value.into(),
        }
    }
}

impl Accessible for TextField {
    fn spec(&self) -> Spec {
        spec("text-field", &self.test_id, Some(self.name.as_str()))
    }
}

impl RenderOnce for TextField {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = theme::palette(cx);
        control("text-field", &self.test_id, &self.name, false, None)
            .aria_value(self.value.clone())
            .h(px(faustian_tokens::size::CONTROL))
            .px(px(faustian_tokens::space::S3))
            .rounded(px(faustian_tokens::radius::SM))
            .bg(color(p.bg_2))
            .text_color(color(p.tx_1))
            .child(self.value)
    }
}

macro_rules! selectable {
    ($ty:ident, $cid:literal, $doc:literal) => {
        #[doc = $doc]
        #[derive(IntoElement)]
        pub struct $ty {
            test_id: TestId,
            name: Name,
            selected: bool,
            on_click: Option<Click>,
        }

        impl $ty {
            pub fn new(test_id: TestId, name: Name, selected: bool) -> Self {
                Self {
                    test_id,
                    name,
                    selected,
                    on_click: None,
                }
            }

            pub fn on_click(
                mut self,
                f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
            ) -> Self {
                self.on_click = Some(Rc::new(f));
                self
            }
        }

        impl Accessible for $ty {
            fn spec(&self) -> Spec {
                spec($cid, &self.test_id, Some(self.name.as_str()))
            }
        }

        impl RenderOnce for $ty {
            fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
                let p = theme::palette(cx);
                control($cid, &self.test_id, &self.name, false, self.on_click)
                    .aria_selected(self.selected)
                    .h(px(faustian_tokens::size::TAB))
                    .px(px(faustian_tokens::space::S4))
                    .bg(color(if self.selected { p.bg_sel } else { p.bg_1 }))
                    .text_color(color(if self.selected { p.tx_1 } else { p.tx_2 }))
                    .child(self.name.as_str().to_string())
            }
        }
    };
}

selectable!(Tab, "tab", "A tab of a tab list.");
// zna5th: a list item is an `AXGroup` on macOS, so a menu item is a list box option.
selectable!(MenuItem, "menu-item", "A menu or list option.");

/// Static text (badge, status pill, banner). Its text goes to AccessKit as the *value*
/// (zna5th, `status-as-label`); there is no accessible name to forget, so only the `test_id`
/// is required.
macro_rules! static_text {
    ($ty:ident, $cid:literal, $doc:literal) => {
        #[doc = $doc]
        #[derive(IntoElement)]
        pub struct $ty {
            test_id: TestId,
            text: SharedString,
        }

        impl $ty {
            pub fn new(test_id: TestId, text: impl Into<SharedString>) -> Self {
                Self {
                    test_id,
                    text: text.into(),
                }
            }
        }

        impl Accessible for $ty {
            fn spec(&self) -> Spec {
                spec($cid, &self.test_id, None)
            }
        }

        impl RenderOnce for $ty {
            fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
                let p = theme::palette(cx);
                base($cid, &self.test_id, &self.text)
                    .px(px(faustian_tokens::space::S3))
                    .rounded(px(faustian_tokens::radius::PILL))
                    .bg(color(p.bg_4))
                    .text_color(color(p.tx_1))
                    .child(self.text)
            }
        }
    };
}

static_text!(Badge, "badge", "A small count or label.");
static_text!(StatusPill, "status-pill", "A status word with its dot.");
static_text!(Banner, "banner", "A status strip.");

#[derive(IntoElement)]
pub struct Meter {
    test_id: TestId,
    name: Name,
    value: f64,
}

impl Meter {
    /// `value` is a fraction, clamped to 0..=1.
    pub fn new(test_id: TestId, name: Name, value: f64) -> Self {
        Self {
            test_id,
            name,
            value: value.clamp(0.0, 1.0),
        }
    }
}

impl Accessible for Meter {
    fn spec(&self) -> Spec {
        spec("meter", &self.test_id, Some(self.name.as_str()))
    }
}

impl RenderOnce for Meter {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = theme::palette(cx);
        control("meter", &self.test_id, &self.name, false, None)
            .aria_numeric_value(self.value)
            .aria_min_numeric_value(0.0)
            .aria_max_numeric_value(1.0)
            .h(px(6.0))
            .w(px(96.0))
            .rounded(px(faustian_tokens::radius::PILL))
            .bg(color(p.bg_4))
            .child(
                div()
                    .h_full()
                    .w(gpui::relative(self.value as f32))
                    .bg(color(p.ember)),
            )
    }
}

/// Anything the components can be turned into, for screens that hold a list of them.
pub fn boxed(e: impl IntoElement) -> AnyElement {
    e.into_any_element()
}
