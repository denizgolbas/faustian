# fa-ui

The native UI crate of Faustian v3 (item v57vpn). Colors, sizes and the component table come
from `faustian-tokens`, which is generated from `design/tokens/tokens.json` and
`design/catalogue/components.json`; this crate has no token source of its own.

| Part | Needs GPUI | What |
|---|---|---|
| `a11y` | no | `TestId`, `Name` (validated), `Spec`, `lint` over specs against the catalogue |
| `theme` | no | which theme is in effect: user choice + system (light/dark/high contrast), `IslandTheme` for islands |
| `i18n` | no | TR/EN text tables (`Key`), `{placeholders}`, the pseudo-language |
| `gpui_ui` | yes (feature `gpui`, default) | components, theme and locale globals, `tree_lint` over GPUI's tree dump |

- A component constructor takes the `test_id` and (where the catalogue wants a name) the accessible name:
  leaving one out does not compile (doc tests), a blank one does not construct.
- GPUI builds its accessibility tree only while a screen reader is connected, so the lint does not
  look at a live tree: it checks the `Spec`s at build/test time and GPUI's own tree dump of a
  headless window (the test context switches the tree on).
- `ci/mutations.sh` plants one fault at a time and requires the matching check to go red.
- Role, name rule, text delivery (`label`/`value`) and the `test_id` pattern come only from the catalogue
  (`faustian_tokens::COMPONENTS`, `TEST_ID_PATTERN`): components and both lints read them there, a test compares
  the `TestId` parser with the pattern, and `ak_role` is the one place that maps catalogue role names to AccessKit.
- A clickable element without a role has no node in GPUI's tree; `a11y::scan_dir` (source scan) is what stops it.
  Screen crates call it over their own `src` in a test.
- Component coverage: `gpui_ui::IMPLEMENTED` + `PENDING` is the whole catalogue (a test).
- Known gap: the `accessibility_id` (AccessKit author id, what UIA `AutomationId` / `AXIdentifier` / AT-SPI id are made from)
  cannot be checked: GPUI 0.3.0's tree dump does not write it (`window/a11y/debug.rs`) and its internals are `pub(crate)`.
  The tree lint reads the element id instead, which the components set from the same `TestId`.
