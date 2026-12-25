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
- Component coverage: `gpui_ui::IMPLEMENTED` + `PENDING` is the whole catalogue (a test).
