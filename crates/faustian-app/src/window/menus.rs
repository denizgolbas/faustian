//! The native menu bar: Faustian (Hakkında, Ayarlar…, Çık), Dosya (Yeni ajan, Pencereyi kapat), Düzen
//! (Kes, Kopyala, Yapıştır, Tümünü seç) and Pencere (Yan yana böl, Terminal, Küçült,
//! Yakınlaştır).
//!
//! The app's own items carry the chords of the key table (`Focus::shortcuts`: `agent.new`,
//! `pane.close`, `app.quit`, `pane.split`, `drawer.toggle`, `settings.open`) and run the table's action as a menu item
//! ([`AppWindow::focus_menu_action`]: its `action` line, source "menu", then what a chord does),
//! so a chord pressed in a page and the menu item do the same thing. Düzen's items are
//! AppKit's `cut:` / `copy:` / `paste:` / `selectAll:` to the first responder: the web view of
//! the page being typed in (the composer, a dialog's field). The table has no chords for them
//! or for the window's; those are the system's.

use faustian_app::focus::{Focus, Shortcut, menu_context};
use faustian_app::lang;
use gpui::{
    App, Context, KeyBinding, Menu, MenuItem, OsAction, OwnedMenuItem, PromptLevel, SharedString,
    Window, actions,
};
use s1_bridge::origin::Platform;
use serde_json::{Value, json};

use super::{AppWindow, report};

actions!(
    faustian_menu,
    [
        About,
        Settings,
        Quit,
        NewAgent,
        CloseWindow,
        Split,
        Drawer,
        Cut,
        Copy,
        Paste,
        SelectAll,
        Minimize,
        Zoom
    ]
);

/// The key table's action behind each app item, for its chord and what it does.
const QUIT: &str = "app.quit";
const NEW_AGENT: &str = "agent.new";
const CLOSE: &str = "pane.close";
const SPLIT: &str = "pane.split";
const DRAWER: &str = "drawer.toggle";
const SETTINGS: &str = "settings.open";

/// Sets the menu bar, its chords and what its items do (once, before the window opens). The
/// chords are the built-in table's until the window reads the user's keymap.json
/// ([`bind`] again).
pub fn install(cx: &mut App) {
    bind(cx, &Focus::new(Platform::current()).shortcuts());
    cx.on_action(|_: &About, cx| on_window(cx, |w, window, cx| w.about(window, cx)));
    cx.on_action(|_: &Quit, cx| on_window(cx, |w, window, _| w.menu_run(QUIT, window)));
    cx.on_action(|_: &NewAgent, cx| on_window(cx, |w, window, _| w.menu_run(NEW_AGENT, window)));
    cx.on_action(|_: &CloseWindow, cx| on_window(cx, |w, window, _| w.menu_run(CLOSE, window)));
    cx.on_action(|_: &Split, cx| on_window(cx, |w, window, _| w.menu_run(SPLIT, window)));
    cx.on_action(|_: &Drawer, cx| on_window(cx, |w, window, _| w.menu_run(DRAWER, window)));
    cx.on_action(|_: &Settings, cx| on_window(cx, |w, window, _| w.menu_run(SETTINGS, window)));
    cx.on_action(|_: &Minimize, cx| on_window(cx, |_, window, _| window.minimize_window()));
    cx.on_action(|_: &Zoom, cx| on_window(cx, |_, window, _| window.zoom_window()));
}

/// Binds the chords of the app's items in `shortcuts` (the window's key table) and Düzen's,
/// and sets the menu bar again, which shows them. After `cx.clear_key_bindings()` when the
/// table changes.
pub fn bind(cx: &mut App, shortcuts: &[Shortcut]) {
    let platform = Platform::current();
    // `KeyBinding::new` wants a 'static str: a few bytes kept per chord, each time the user's
    // keymap.json changes.
    let chord = |action: &str| -> Option<&'static str> {
        shortcuts
            .iter()
            .find(|s| s.action == action && s.args.is_none())
            // A sequence (⌘K ⌘←) is the handover's, never a menu item's.
            .and_then(|s| s.chords.iter().find(|c| !c.contains(' ')))
            .map(|c| &*Box::leak(c.clone().into_boxed_str()))
    };
    let mut bindings = Vec::new();
    if let Some(c) = chord(QUIT) {
        bindings.push(KeyBinding::new(c, Quit, menu_context(c, platform)));
    }
    if let Some(c) = chord(NEW_AGENT) {
        bindings.push(KeyBinding::new(c, NewAgent, menu_context(c, platform)));
    }
    if let Some(c) = chord(CLOSE) {
        bindings.push(KeyBinding::new(c, CloseWindow, menu_context(c, platform)));
    }
    if let Some(c) = chord(SPLIT) {
        bindings.push(KeyBinding::new(c, Split, menu_context(c, platform)));
    }
    if let Some(c) = chord(DRAWER) {
        bindings.push(KeyBinding::new(c, Drawer, None));
    }
    if let Some(c) = chord(SETTINGS) {
        bindings.push(KeyBinding::new(c, Settings, None));
    }
    if cfg!(target_os = "macos") {
        bindings.extend([
            KeyBinding::new("cmd-x", Cut, None),
            KeyBinding::new("cmd-c", Copy, None),
            KeyBinding::new("cmd-v", Paste, None),
            KeyBinding::new("cmd-a", SelectAll, None),
            KeyBinding::new("cmd-m", Minimize, None),
        ]);
    }
    cx.bind_keys(bindings);
    // The menu bar shows the chords bound when it is set.
    cx.set_menus(menus());
}

/// The menu bar, in order.
fn menus() -> Vec<Menu> {
    let menu = |name: &str, items: Vec<MenuItem>| Menu {
        name: SharedString::from(name.to_string()),
        items,
        disabled: false,
    };
    vec![
        menu(
            "Faustian",
            vec![
                MenuItem::action(lang::say("Faustian Hakkında", "About Faustian"), About),
                MenuItem::separator(),
                MenuItem::action(lang::say("Ayarlar…", "Settings…"), Settings),
                MenuItem::separator(),
                MenuItem::action(lang::say("Faustian'dan Çık", "Quit Faustian"), Quit),
            ],
        ),
        menu(
            lang::say("Dosya", "File"),
            vec![
                MenuItem::action(lang::say("Yeni ajan", "New Agent"), NewAgent),
                MenuItem::separator(),
                MenuItem::action(lang::say("Pencereyi kapat", "Close Window"), CloseWindow),
            ],
        ),
        menu(
            lang::say("Düzen", "Edit"),
            vec![
                MenuItem::os_action(lang::say("Kes", "Cut"), Cut, OsAction::Cut),
                MenuItem::os_action(lang::say("Kopyala", "Copy"), Copy, OsAction::Copy),
                MenuItem::os_action(lang::say("Yapıştır", "Paste"), Paste, OsAction::Paste),
                MenuItem::os_action(
                    lang::say("Tümünü seç", "Select All"),
                    SelectAll,
                    OsAction::SelectAll,
                ),
            ],
        ),
        menu(
            lang::say("Pencere", "Window"),
            vec![
                MenuItem::action(lang::say("Yan yana böl", "Split Side by Side"), Split),
                MenuItem::action(lang::say("Terminal", "Terminal"), Drawer),
                MenuItem::separator(),
                MenuItem::action(lang::say("Küçült", "Minimize"), Minimize),
                MenuItem::action(lang::say("Yakınlaştır", "Zoom"), Zoom),
            ],
        ),
    ]
}

/// Runs `f` on the app's window (there is one), once the event that ran the action is done.
/// A chord (⌘Q, ⌘N, ⌘W, ⌘M) is dispatched inside the window, which cannot be updated from
/// there: run at once, the update failed and the chord, taken all the same, did nothing (the
/// menu item, run from outside the window, worked).
fn on_window(
    cx: &mut App,
    f: impl FnOnce(&mut AppWindow, &mut Window, &mut Context<AppWindow>) + 'static,
) {
    let Some(w) = cx
        .windows()
        .into_iter()
        .find_map(|w| w.downcast::<AppWindow>())
    else {
        return;
    };
    cx.defer(move |cx| {
        if let Err(e) = w.update(cx, |this, window, cx| f(this, window, cx)) {
            report("error", json!({"stage": "menu", "msg": e.to_string()}));
        }
    });
}

/// The menu bar as set, for the test driver's `menu.items`: each menu's items with their
/// chords (`cmd-n`, none) and, for Düzen's, the system action they send.
#[cfg_attr(not(feature = "automation"), allow(dead_code))]
pub(crate) fn items(cx: &App) -> Value {
    let keymap = cx.key_bindings();
    let keymap = keymap.borrow();
    let menus = cx.get_menus().unwrap_or_default();
    Value::Array(
        menus
            .iter()
            .map(|m| {
                let items: Vec<Value> = m
                    .items
                    .iter()
                    .filter_map(|i| match i {
                        OwnedMenuItem::Action {
                            name,
                            action,
                            os_action,
                            ..
                        } => {
                            let chord =
                                keymap.bindings_for_action(action.as_ref()).next().map(|b| {
                                    b.keystrokes()
                                        .iter()
                                        .map(|k| k.unparse(gpui::OperatingSystem::Mac))
                                        .collect::<Vec<_>>()
                                        .join(" ")
                                });
                            Some(json!({
                                "name": name.to_string(),
                                "chord": chord,
                                "system": os_action.map(system_name),
                            }))
                        }
                        _ => None,
                    })
                    .collect();
                json!({"name": m.name.to_string(), "items": items})
            })
            .collect(),
    )
}

/// The system's name of a Düzen action (AppKit's selector, without its colon).
fn system_name(o: OsAction) -> &'static str {
    match o {
        OsAction::Cut => "cut",
        OsAction::Copy => "copy",
        OsAction::Paste => "paste",
        OsAction::SelectAll => "selectAll",
        OsAction::Undo => "undo",
        OsAction::Redo => "redo",
    }
}

/// The system action of the item named `name` (Düzen's: `cut`, `copy`, `paste`, `selectAll`),
/// none for an item of the app's or no item: what the driver's `menu.run` sends down the
/// window's responder chain (orm6oj).
#[cfg_attr(not(feature = "automation"), allow(dead_code))]
pub(crate) fn system_action(name: &str, cx: &App) -> Option<&'static str> {
    cx.get_menus().unwrap_or_default().iter().find_map(|m| {
        m.items.iter().find_map(|i| match i {
            OwnedMenuItem::Action {
                name: n,
                os_action: Some(o),
                ..
            } if n.as_str() == name => Some(system_name(*o)),
            _ => None,
        })
    })
}

/// Runs the menu item named `name` as choosing it does (the test driver's `menu.run`); false
/// when there is none. Düzen's items go to the first responder: they are not run here, the
/// driver sends them itself ([`system_action`]).
#[cfg_attr(not(feature = "automation"), allow(dead_code))]
pub(crate) fn run(name: &str, cx: &mut App) -> bool {
    let action = cx.get_menus().unwrap_or_default().iter().find_map(|m| {
        m.items.iter().find_map(|i| match i {
            OwnedMenuItem::Action {
                name: n,
                action,
                os_action: None,
                ..
            } if n.as_str() == name => Some(action.boxed_clone()),
            _ => None,
        })
    });
    match action {
        // After the update the driver runs this in (the item updates the window itself).
        // Into the app's window, as a click on the item reaches it: on Windows a web view
        // with the OS focus leaves GPUI no active window, and `App::dispatch_action` then
        // reached no handler of the window (pull request #538's menu test).
        Some(action) => {
            cx.defer(move |cx| {
                let Some(win) = cx.active_window().or_else(|| cx.windows().first().copied()) else {
                    return cx.dispatch_action(action.as_ref());
                };
                let sent = win.update(cx, |_, window, cx| {
                    window.dispatch_action(action.boxed_clone(), cx);
                });
                if sent.is_err() {
                    cx.dispatch_action(action.as_ref());
                }
            });
            true
        }
        None => false,
    }
}

impl AppWindow {
    /// A menu item of the app's: what the key table's `action` does when its chord is pressed.
    fn menu_run(&mut self, action: &str, window: &mut Window) {
        self.focus_menu_action(action, None, window);
    }

    /// "Faustian Hakkında": the app's name and version in the system's alert (only reported
    /// under the test driver, so nothing comes up).
    fn about(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let version = env!("CARGO_PKG_VERSION");
        report("menu", json!({"action": "about", "version": version}));
        if crate::drive::active() {
            return;
        }
        let detail = format!("{} {version}", lang::say("Sürüm", "Version"));
        let answer = window.prompt(
            PromptLevel::Info,
            "Faustian",
            Some(&detail),
            &[lang::say("Tamam", "OK")],
            cx,
        );
        cx.background_executor()
            .spawn(async move {
                let _ = answer.await;
            })
            .detach();
    }
}
