//! The proven window in a test (plan/19-pencere-kaniti-tr.md): the connection the hub takes as
//! the Faustian window, the only one that does the owner's work (it answers the cards).
#![allow(dead_code)]

use faustian_hub_client::HubOpts;
use faustian_link::auth::UiKey;
use faustian_proto::Role;

/// `o` as the Faustian window's: role `ui`, with a window key that a hub this connection starts
/// gets on its stdin, so the hub takes it as its proven window.
pub fn proven(o: HubOpts) -> HubOpts {
    let key = UiKey::new().expect("random bytes for a window key");
    let mut o = window(o, &key);
    o.starter.ui_key = Some(key);
    o
}

/// The key a hub that `first` starts gets on its stdin: a connection made with
/// [`window`]`(…, &key)` after it is the hub's proven window.
pub fn key_for(first: &mut HubOpts) -> UiKey {
    let key = UiKey::new().expect("random bytes for a window key");
    first.starter.ui_key = Some(key.clone());
    key
}

/// `o` as the window's whose key is `key` (role `ui`).
pub fn window(mut o: HubOpts, key: &UiKey) -> HubOpts {
    o.link.role = Role::Ui;
    o.link.ui_key = Some(key.clone());
    o
}
