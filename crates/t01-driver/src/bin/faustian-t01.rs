//! `faustian-t01`: the T-0.1 demo app. A GPUI window with a native top bar (a button, two
//! labels, a text field, a label the island writes to) over a web island (`faustian-island://demo/`,
//! bridge v0). Built with the feature `automation` and started with `--automation`, it is driven
//! by `t01-drive`; without the feature it has no driver at all.
//!
//! ```text
//! faustian-t01 [--automation ADDR --automation-home DIR] [--hidden] [--exit-after-ms N]
//!              [--mutate NAME]   (test-hooks builds only)
//! ```

#[path = "../gui/mod.rs"]
mod gui;

fn main() {
    gui::main();
}
