# Instructions for coding agents

Faustian v3 is a Rust workspace. These rules apply to every agent and every contributor.

## Licence: no copying from GPL or AGPL code

- Do **not** copy, paste, translate or closely paraphrase code from GPL, AGPL, LGPL or other
  copyleft projects. This includes the Zed editor crates (GPL-3.0); Zed's GPUI (Apache-2.0) is fine.
- Read such code only to understand an idea, then write your own implementation from the spec.
- Add a dependency only if its licence is on the allow-list in `deny.toml`
  (MIT, Apache-2.0, BSD, ISC, MPL-2.0, Zlib, Unicode, CC0, Unlicense). `cargo deny check` runs in CI
  and fails on anything else. A new licence needs an owner decision recorded in `plan/13-sahip-kararlari.md`.
- Every stand-alone Cargo workspace under `crates/` carries its own `deny.toml`.

## UI thread

- The UI thread never waits on disk, the keychain, the network or a child process. Do that work on a
  worker thread and send the result back. Debug builds run a 50 ms watchdog on the UI thread
  (`crates/faustian-watchdog`, budget B17).

## Performance

- Per-PR perf checks count instructions and fail at +5 %. A reviewer may accept a regression with the
  `perf-accepted` label and a written reason. Do not loosen a gate to make a PR pass.

## Before you push

- `cargo fmt`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass.
- Push your own branch and open a PR to `v3`. Never push or open a PR against `main` (that is v2).
