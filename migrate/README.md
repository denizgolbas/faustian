# migrate/

Machine-readable inventory of a Faustian 2 home, for the importer (MIG-1.1), the cutover (P4) and the checks around them.
Source of truth for the rows: `plan/08-platforms-release-deep.md` §2.3-2.5 (tables), plus the files the guard release and v3 add (§2.2, §2.6, §2.9).

| File | What |
|---|---|
| `v2-files.toml` | One `[[file]]` row per table row of the plan, in the plan's order: path patterns, format, strictness (and the sidecar v3 must use instead of adding fields), who writes it in v2, what Preview does with it and what v3 does at cutover. The header of the file explains every field. |
| `v2-fixtures/home/` | A v2-shaped home as a git checkout can hold it: `.faustian/…`, the slots under `~`, the editor's user-data folder, a demo repository with in-repo files. Contents follow v2's own formats (v2 test fixtures and the code that writes them) and hold no secret and no real path. |
| `v2-fixtures/fixtures.toml` | What a checkout cannot hold: links, modes, and the scaffold (files that are not Faustian's). The repository's `.git` is made by the generator. |

## The generator and the checks

```sh
cargo run -p faustian-v2home -- generate /tmp/v2home      # builds the home (83 files)
# `generate` only builds into an empty or new folder, and refuses a target that is, is inside or contains the real
# home's .faustian, .faustian-preview or Library/LaunchAgents (links resolved). There is no --force.
cargo run -p faustian-v2home -- check                     # what CI runs (.github/workflows/v2-files.yml)
cargo test -p faustian-v2home
```

`check` fails when:

- a row of the plan's tables has no row in the TOML, or a TOML row names a plan row that is gone (the plan's first cell is copied verbatim into `plan_cell`);
- a file of the generated home matches no row (a row that was removed, or a file v2 now writes that nobody classified);
- a row has paths, matches no created file, and gives no `no_fixture` reason;
- the TOML itself is unsound (unknown format or action, a strict row without a sidecar, two rows with one id…).

A file matches at most one row (`no_file_belongs_to_two_rows`), so the importer's action for a file is never ambiguous. Rows about keys inside a file (`faustian.*` settings, keys inside the editor's `state.vscdb`, the tunnel token) are checked differently: the fixture `settings.json` must hold every key a settings row lists, and every `faustian.*` key it holds must be in some row.

## Adding a v2 file

1. Add the row to the plan's table, then to `v2-files.toml` (same place, same first cell).
2. Add a sample file to `v2-fixtures/home/` in the format v2 writes it, or give `no_fixture` and say why.
3. `cargo test -p faustian-v2home`.

## Carried-over settings

`cfg-carried-over`: `faustian.voice.enabled`, `faustian.chats.closeHandedOver` and `faustian.chats.flatList` are contributed by v2's `package.json` but are not in the plan's settings mapping. The owner decided they carry over to v3 with the same meaning, so the row is `copy` at Preview and `adopt` at P4.
