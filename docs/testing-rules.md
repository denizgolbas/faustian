# Testing rules for coding agents

Short form of plan/10-testing.md §6 and §7. AGENTS.md points here. A CI lane enforces the rules marked **(CI)**.

## Rules for every change

1. **No behaviour change without a test in the same PR (CI).** A bug fix adds a test that fails before the fix; the PR text shows the failing output, then the passing output. `ci/no_test_check.py` reads the tests of each changed crate (or `hub/` folder) at the merge base and at HEAD: the PR fails when no test of that crate is new or changed, or when a test of that crate was removed. Comments and strings are stripped first, so a commented `#[test]` counts for nothing; a test in another crate does not count; an empty file under `tests/` is not a test. It is a token-level read, not a compile (a cfg'd-out test still counts). The only way around it is the label `no-test-needed`, set by a human, plus a line `No-test reason: <why>` in the PR body. The job reads the labels when it runs; after setting the label, re-run the `rules` job.
2. **Test at the lowest level that can fail.** Unit before integration before E2E. A new E2E test needs one sentence in the PR on why a lower test cannot cover it.
3. **No fixed sleeps in test code (CI).** `thread::sleep`, `tokio::time::sleep`, `sleep(Duration::from_*(<number>))`, GPUI `.timer(Duration::from_*(<number>))`, and `setTimeout(.., <number>)` or `sleep(<number>)` in hub JS tests fail `ci/sleep_lint.py`. Wait on a condition (`run_until_parked()`, the driver's `wait_for`, a `waitFor(event)` helper) or use a fake clock. Where time really has to pass (a fake server that throttles on purpose, a "nothing happens while paused" check), add `// sleep-ok: <reason>` at the end of the sleep's own line or as a comment line of its own directly above it. The reason has at least 8 characters and at least two words with letters; a marker inside a string, below the sleep, or on the line of another sleep does not count. The lint prints every honoured marker as `file:line: reason` with a total, and with `--base` the markers a PR adds (log and step summary); review reads them. Test helper files (`test_util*.rs`, `testing.rs`, hub `helpers.js`) count as test code. Carried-over v2 tests are listed per file in `ci/sleep-allowlist.txt`; that list may only shrink, and CI fails a PR that adds a line.
4. **Never weaken a test to make it pass.** Deleting a test, loosening an assertion, raising a timeout, adding a retry, or `#[ignore]` goes under a "Test changes" heading in the PR and needs a human's approval.
5. **No network, no real accounts, no real home folder.** Every test gets a scratch `FAUSTIAN_HOME` and free ports.
6. **Run what you changed before asking for review** and paste the command and its result line into the PR. Claims without output are not accepted.
7. Snapshots (`insta`) are updated only for the tests the change is meant to affect, and the PR names them.

## Lanes

| Lane | Runs | What |
|---|---|---|
| `ci-pr-fast` | every PR, Linux, ≤ 8 min (drafts run only the rules and cargo-deny) | rules above, quarantine check with the 7-day limit, fmt, clippy, unit tests, cargo-deny, Node tests of touched `hub/` folders |
| `ci-pr-full` | ready PRs and pushes to `v3`, Linux + Windows, ≤ 25 min | integration tests (Linux; every target on Windows and on pushes), Windows clippy, stand-alone crates, 2 retries, flaky report, fmt and cargo-deny on pushes to `v3` (PRs get them from `ci-pr-fast`), 30x stress of changed crates (half under CPU load) |
| `ci-nightly` | by hand (`gh workflow run ci-nightly.yml --ref v3`; no cron while `main` is the default branch), Linux + Windows + macOS, ≤ 3 h | everything, stress of the whole workspace, quarantined tests, flaky-test issue |

No macOS job runs on pull requests. Tests run with `cargo nextest` (`--profile ci`: 2 retries, JUnit output). A test binary with `harness = false` cannot be listed by nextest: add it to `default-filter` in `.config/nextest.toml` **and** as a `cargo test --test` step in `ci-pr-full.yml` and `ci-nightly.yml` (today: `t02-headless::render_image`).

## Flaky tests

- A test that fails and then passes on retry keeps the run green and is **reported** (job summary of the run, artifact `flake-report/`, and a nightly issue). Retries find flakes; they do not hide them.
- Fix it within 2 working days, or add it to `quarantine.toml` with `name`, `owner`, `since`, `reason`. Quarantined tests are left out of PR lanes and run nightly without blocking.
- At most 10 entries, 7 days each (`ci-pr-fast` fails every PR after that: fix it, or delete it with a human's approval). A quarantined test must not be named under `acceptance/`: it cannot prove a parity row or gate item.
- Changes to `quarantine.toml`, `ci/` and workflows need a human review.

## Limits of these checks (known, not fixed)

- The guards run the PR's own copy of `ci/` and the workflows, so a PR can switch a guard off by editing it. Review of changes to `ci/`, workflows, `quarantine.toml` and the allow-list is by a human by convention; `v3` has no branch protection or CODEOWNERS yet.
- "The label was set by a human" cannot be enforced while agents act as the owner's GitHub user: the check only rejects labels set by a bot account.
- The sleep lint is regex-based. Forms it still misses: a delay in a variable passed to `sleep`/`thread::sleep` through a wrapper function, sleeps behind a macro, and helpers outside the file-name patterns above.
- The no-test check does not compile: it cannot tell a cfg'd-out test from a live one.
