//! UI-S1.7 spike (h5mf9j): focus handover between the native shell and a web island, on top
//! of bridge v0 (s1-bridge).
//!
//! - [`args`]: the binary's arguments;
//! - [`chord`]: a key chord and its one spelling (`cmd-k`, `shift-f6`);
//! - [`keymap`]: the key table as data: `klavye` (in force) and `plan03` in `keys/`, or a file;
//! - [`msg`]: `focus.enter`, `focus.leave`, `focus.changed`, `key.chord`, `key.reserved`;
//! - [`handover`]: who has the keyboard and where it goes next: Tab order, F6 regions,
//!   reserved chords, and what a page may and may not ask for;
//! - [`assets`]: `focus.js` (the page side) and the focus test's island page;
//! - [`test_run`]: the scripted focus test every host runs with `--focus-test`;
//! - [`mutate`]: deliberate faults (cargo feature `test-hooks` only) that the test must catch.
//!
//! Nothing in the library needs a window: it is tested on every OS. The hosts are in the
//! binary (`faustian-focus`).

pub mod args;
pub mod assets;
pub mod chord;
pub mod handover;
pub mod keymap;
pub mod msg;
pub mod mutate;
pub mod test_run;

/// Title of the spike's window.
pub const WINDOW_TITLE: &str = "Faustian odak devri denemesi";

/// Height of the native bars above and below the island, in logical pixels.
pub const BAR_HEIGHT: f32 = 40.0;
