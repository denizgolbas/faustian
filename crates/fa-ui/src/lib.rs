//! `fa-ui`: the native UI crate of Faustian v3 (item v57vpn; plan/03, plan/13).
//!
//! Layout:
//! - [`a11y`]: [`a11y::TestId`], [`a11y::Name`], the [`a11y::Spec`] every component reports and
//!   the [`a11y::lint`] CI runs (stack independent).
//! - [`theme`]: which token theme is in effect (light, dark, warm dark, high contrast, follow
//!   the system); stack independent.
//! - [`i18n`]: TR/EN text tables and the pseudo-language; stack independent.
//! - `gpui_ui` (feature `gpui`, on by default): the components, the theme and locale globals.
//!
//! Colors, sizes and the component table come from `faustian-tokens`, generated from
//! `design/tokens/tokens.json` and `design/catalogue/components.json`; there is no second source.
//!

pub mod a11y;
pub mod i18n;
pub mod theme;

#[cfg(feature = "gpui")]
pub mod gpui_ui;
