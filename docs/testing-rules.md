# Testing rules for coding agents

Short form of plan/10-testing.md §6 and §7. AGENTS.md points here. A CI lane enforces the rules marked **(CI)**.

## Rules for every change

1. **No behaviour change without a test in the same PR (CI).** A bug fix adds a test that fails before the fix; the PR text shows the failing output, then the passing output. `ci/no_test_check.py` fails a PR that changes product source (`crates/*/src`, `xtask/src`, `hub/**`) and adds or changes no test. The only way around it is the label `no-test-needed`, set by a human, plus a line `No-test reason: <why>` in the PR body.
2. **Test at the lowest level that can fail.** Unit before integration before E2E. A new E2E test needs one sentence in the PR on why a lower test cannot cover it.
3. **No fixed sleeps in test code (CI).** `thread::sleep`, `tokio::time::sleep`, `sleep(Duration::from_*(<number>))`, GPUI `.timer(Duration::from_*(<number>))`, and `setTimeout(.., <number>)` or `sleep(<number>)` in hub JS tests fail `ci/sleep_lint.py`. Wait on a condition (`run_until_parked()`, the driver's `wait_for`, a `waitFor(event)` helper) or use a fake clock. Carried-over v2 tests are listed per file in `ci/sleep-allowlist.txt`; that list may only shrink, and CI fails a PR that adds a line.
4. **Never weaken a test to make it pass.** Deleting a test, loosening an assertion, raising a timeout, adding a retry, or `#[ignore]` goes under a "Test changes" heading in the PR and needs a human's approval.
5. **No network, no real accounts, no real home folder.** Every test gets a scratch `FAUSTIAN_HOME` and free ports.
6. **Run what you changed before asking for review** and paste the command and its result line into the PR. Claims without output are not accepted.
7. Snapshots (`insta`) are updated only for the tests the change is meant to affect, and the PR names them.

## Lanes

| Lane | Runs | What |
|---|---|---|
| `ci-pr-fast` | every PR (also drafts), Linux, ≤ 8 min | rules above, quarantine check, fmt, clippy, unit tests, Node tests of touched `hub/` folders |
| `ci-pr-full` | ready PRs and pushes to `v3`, Linux + Windows, ≤ 25 min | all test targets, 2 retries, flaky report, 30x stress of changed crates (half under CPU load) |
| `ci-nightly` | nightly and by hand, Linux + Windows + macOS, ≤ 3 h | everything, stress of the whole workspace, quarantined tests, expiry check, flaky-test issue |

No macOS job runs on pull requests. Tests run with `cargo nextest` (`--profile ci`: 2 retries, JUnit output).

## Flaky tests

- A test that fails and then passes on retry keeps the run green and is **reported** (job summary of the run, artifact `flake-report/`, and a nightly issue). Retries find flakes; they do not hide them.
- Fix it within 2 working days, or add it to `quarantine.toml` with `name`, `owner`, `since`, `reason`. Quarantined tests are left out of PR lanes and run nightly without blocking.
- At most 10 entries, 7 days each (the nightly check fails after that: fix it, or delete it with a human's approval). A quarantined test must not be named under `acceptance/`: it cannot prove a parity row or gate item.
- Changes to `quarantine.toml`, `ci/` and workflows need a human review.
