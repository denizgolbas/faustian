//! GPUI binding: theme and locale globals, and the components.
//!
//! A component cannot be built without its accessible name and `test_id`. The control example
//! compiles, so the two `compile_fail` ones below fail for the missing arguments and not for a
//! wrong import:
//!
//! ```
//! use fa_ui::{a11y::{Name, TestId}, gpui_ui::Button};
//! let _ = Button::new(TestId::lit("pano.button.open"), Name::lit("Open"));
//! ```
//!
//! ```compile_fail
//! use fa_ui::gpui_ui::Button;
//! let _ = Button::new(); // no test_id, no name
//! ```
//!
//! ```compile_fail
//! use fa_ui::{a11y::TestId, gpui_ui::Button};
//! let _ = Button::new(TestId::lit("pano.button.open")); // no name
//! ```

mod components;
pub mod locale;
pub mod theme;
pub mod tree_lint;

pub use components::*;

use faustian_tokens::Rgba;

/// A token color as a GPUI color.
pub fn color(c: Rgba) -> gpui::Rgba {
    gpui::rgba(c.to_rgba_u32())
}
