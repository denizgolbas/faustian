//! UI-1.28 (vzc23z): the accessibility tree of what GPUI draws of the window, view by view,
//! on GPUI's headless test platform (no display, no screen reader: the tree is activated as a
//! reader's first request would). Each view's tree, cut down to what a reader is told (role,
//! name, text, level, actions, in tree order), is the one `tests/fixtures/a11y/skeleton.json`
//! holds; a difference between the systems is written there by name.
//!
//! GPUI's tree dump has no `live` field, so how each line is said as it appears is checked
//! against the same file from the skeleton's own table ([`skeleton::live`]), not from the
//! tree; `ci/a11y/` reads it through the systems' own APIs (AT-SPI and UI Automation), where
//! the live setting shows.

use std::rc::Rc;

use faustian_app::skeleton::{self, Band, BandButton, BandKind, Hooks, Press, Skeleton};
use gpui::{
    Context, FocusHandle, IntoElement, ParentElement, Render, Styled, TestAppContext,
    VisualTestContext, Window, accesskit::Live, div,
};
use serde_json::{Map, Value, json};

/// A view of the skeleton: the model of the top bar and the bands, and whether a pane sleeps.
struct View {
    name: &'static str,
    title: FocusHandle,
    gear: FocusHandle,
    stops: Vec<FocusHandle>,
    asleep: bool,
}

impl View {
    fn skeleton(&self) -> Skeleton {
        let b = |test_id: &str, label, main, n: usize, press| BandButton {
            test_id: test_id.into(),
            label,
            main,
            focus: self.stops[n].clone(),
            press,
        };
        let band = |kind, line: &str, more, buttons| Band {
            kind,
            line: line.into(),
            more,
            buttons,
            told: skeleton::told(kind, false),
        };
        let bands = match self.name {
            "hub-failure" => vec![band(
                BandKind::HubFailure,
                "Hub'a ulaşılamadı.",
                None,
                vec![],
            )],
            "page-failure" => vec![band(
                BandKind::PageFailure,
                "Sohbetin sayfası açılamadı.",
                None,
                vec![b(
                    "app.button.page-retry",
                    "Yeniden dene",
                    false,
                    0,
                    Press::Retry,
                )],
            )],
            "leave" => vec![band(
                BandKind::Leave,
                "2 ajan çalışıyor.",
                Some("Arka planda bitsin ya da durdur."),
                vec![
                    b(
                        "app.button.leave-finish",
                        "Arka planda bitsin",
                        true,
                        0,
                        Press::Leave(0),
                    ),
                    b(
                        "app.button.leave-stop",
                        "Durdur ve çık",
                        false,
                        1,
                        Press::Leave(1),
                    ),
                    b(
                        "app.button.leave-cancel",
                        "Vazgeç",
                        false,
                        2,
                        Press::Leave(2),
                    ),
                ],
            )],
            "restart-asked" => vec![band(
                BandKind::RestartAsked,
                "2 ajan çalışıyor.",
                Some("Hub yeniden başlarken hepsi durur."),
                vec![
                    b(
                        "app.button.restart-stop",
                        "Durdur ve yeniden başlat",
                        true,
                        0,
                        Press::Restart(0),
                    ),
                    b(
                        "app.button.restart-cancel",
                        "Vazgeç",
                        false,
                        1,
                        Press::Restart(1),
                    ),
                ],
            )],
            "restarting" => vec![band(
                BandKind::Restarting,
                "Hub yeniden başlatılıyor…",
                Some("Yalnız hub'ı başlatan pencere değiştirebilir."),
                vec![],
            )],
            "unproven" => vec![band(
                BandKind::Unproven,
                "Hub'ı bu pencere başlatmadı.",
                Some("Yalnız hub'ı başlatan pencere değiştirebilir."),
                vec![b(
                    "app.button.unproven-restart",
                    "Ajanları durdurup hub'ı yeniden başlat",
                    false,
                    0,
                    Press::AskRestart,
                )],
            )],
            _ => vec![],
        };
        let plain = self.name == "plain";
        Skeleton {
            project: (!plain).then(|| "Ödeme".to_string()),
            branch: (!plain).then(|| "main".to_string()),
            status: if plain {
                String::new()
            } else {
                "Bağlı".into()
            },
            keyed: false,
            bands,
            turkish: true,
        }
    }
}

impl Render for View {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let hooks = Hooks {
            title: self.title.clone(),
            gear: self.gear.clone(),
            press: Rc::new(|_, _, _| {}),
            key: Rc::new(|_, _, _, _| {}),
            tag: skeleton::untagged,
        };
        let s = self.skeleton();
        div()
            .size_full()
            .flex()
            .flex_col()
            .children(skeleton::top(&s, &hooks))
            .children(self.asleep.then(|| {
                div().relative().flex_1().child(skeleton::asleep(
                    [0.0, 0.0, 400.0, 300.0],
                    1,
                    "w:c",
                    None,
                    true,
                    &hooks.press,
                ))
            }))
    }
}

/// The views: the window with nothing under its top bar (`plain`: no chat shown, so no
/// project, branch or status), each band under a chat's top bar, and a pane asleep.
const VIEWS: [&str; 8] = [
    "plain",
    "hub-failure",
    "page-failure",
    "leave",
    "restart-asked",
    "restarting",
    "unproven",
    "asleep",
];

fn tree_of(name: &'static str, cx: &mut TestAppContext) -> Value {
    let (view, cx): (_, &mut VisualTestContext) = cx.add_window_view(|_, cx| View {
        name,
        title: cx.focus_handle(),
        gear: cx.focus_handle(),
        stops: (0..3).map(|_| cx.focus_handle()).collect(),
        asleep: name == "asleep",
    });
    let _ = view;
    cx.simulate_accessibility_activation();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let json = cx
        .update(|window, _| {
            assert!(
                window.is_a11y_active(),
                "activation did not reach the window"
            );
            window.debug_a11y_tree_json()
        })
        .expect("a tree was built after activation");
    serde_json::from_str(&json).unwrap()
}

/// What a reader is told of a tree, node by node in tree order from its root (the window
/// itself left out): role, name, text, level, actions, and the `test_id` it has.
fn told(tree: &Value) -> Vec<Value> {
    let nodes = tree["nodes"].as_object().expect("nodes");
    let mut out = Vec::new();
    fn walk(id: &Value, nodes: &Map<String, Value>, out: &mut Vec<Value>) {
        let key = match id {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        let Some(n) = nodes.get(&key) else {
            return;
        };
        let aria = &n["aria"];
        if aria["role"] != "Window" {
            let mut m = Map::new();
            m.insert("role".into(), aria["role"].clone());
            // `Name("app.button.settings")` (debug builds only).
            if let Some(id) = n["element_id"].as_str() {
                let id = id.trim_start_matches("Name(\"").trim_end_matches("\")");
                m.insert("id".into(), json!(id));
            }
            for k in ["label", "value", "level"] {
                if !aria[k].is_null() {
                    m.insert(k.into(), aria[k].clone());
                }
            }
            if let Some(a) = aria["on_action"].as_array().filter(|a| !a.is_empty()) {
                m.insert("actions".into(), Value::Array(a.clone()));
            }
            out.push(Value::Object(m));
        }
        for c in n["children"].as_array().into_iter().flatten() {
            walk(c, nodes, out);
        }
    }
    walk(&tree["root"], nodes, &mut out);
    out
}

fn fixture() -> Value {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/a11y/skeleton.json"
    ))
    .expect("tests/fixtures/a11y/skeleton.json");
    serde_json::from_str(&text).expect("JSON")
}

fn os() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(windows) {
        "windows"
    } else {
        "linux"
    }
}

fn live_word(l: Option<Live>) -> Value {
    match l {
        None => Value::Null,
        Some(Live::Polite) => json!("polite"),
        Some(Live::Assertive) => json!("assertive"),
        Some(Live::Off) => json!("off"),
    }
}

/// Every view's tree is the one the file holds; a view the file names for this system by name
/// (`os.<system>.views`) is that one there.
#[gpui::test]
fn each_views_tree_is_the_one_its_snapshot_holds(cx: &mut TestAppContext) {
    let want = fixture();
    let mut wrong = Vec::new();
    for name in VIEWS {
        let got = told(&tree_of(name, cx));
        let expected = want["os"][os()]["views"]
            .get(name)
            .unwrap_or(&want["views"][name]);
        if Value::Array(got.clone()) != *expected {
            wrong.push(format!(
                "{name}: got\n{}",
                serde_json::to_string_pretty(&got).unwrap()
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

/// How each view's lines are said as they appear: the status politely, each band's line as the
/// skeleton's table says, the file's `live` (and, for a system that differs, `os.<system>.live`).
#[gpui::test]
fn each_views_lines_are_said_as_the_snapshot_holds(cx: &mut TestAppContext) {
    let want = fixture();
    let mut wrong = Vec::new();
    for name in VIEWS {
        let (view, _) = cx.add_window_view(|_, cx| View {
            name,
            title: cx.focus_handle(),
            gear: cx.focus_handle(),
            stops: (0..3).map(|_| cx.focus_handle()).collect(),
            asleep: false,
        });
        let s = view.read_with(cx, |v, _| v.skeleton());
        let mut got = Map::new();
        if !s.status.is_empty() {
            got.insert(
                "app.label.status".into(),
                live_word(Some(skeleton::STATUS_LIVE)),
            );
        }
        for b in &s.bands {
            got.insert(
                b.kind.line_id().into(),
                live_word(skeleton::live(b.kind, b.told)),
            );
        }
        let expected = want["os"][os()]["live"]
            .get(name)
            .unwrap_or(&want["live"][name]);
        if Value::Object(got.clone()) != *expected {
            wrong.push(format!("{name}: got {}", Value::Object(got)));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
