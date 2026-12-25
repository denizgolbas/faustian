#!/usr/bin/env python3
"""Mutation self-test for faustian-hub-wire: a check that cannot fail is worth nothing.

Each mutant plants one fault in the source, runs the tests that must catch it, and puts the file
back. The run fails when a mutant survives (its tests pass) or when a mutant's text is no longer in
the source (the mutant went stale).

    python3 crates/faustian-hub-wire/mutants.py [--only NAME,NAME] [--list] [--no-ask-timing]

Run from the repository root. Release build (the timing tests are only valid there). Windows-only
mutants run only on Windows; the others everywhere.
"""

import argparse
import os
import subprocess
import sys
import time

CRATE = "crates/faustian-hub-wire"
PROTO = "crates/faustian-proto"

# name, file, old, new, tests (cargo test target and filter), windows only
MUTANTS = [
    ("lanes-reversed", f"{CRATE}/src/lanes.rs",
     "        for lane in LANES {\n            let i = lane as usize;\n            if let Some(p)",
     "        for lane in LANES.iter().rev().copied() {\n            let i = lane as usize;\n            if let Some(p)",
     [("wire", "an_ask_overtakes"), ("acceptance", "a_5_mb_body")], False),
    ("no-chunks", f"{CRATE}/src/encode.rs",
     "            chunks: protocol >= 4,",
     "            chunks: false,",
     [("wire", "large_results_go_as_chunks"), ("acceptance", "a_5_mb_body")], False),
    ("no-hard-limit", f"{CRATE}/src/lanes.rs",
     "        if self.total().saturating_add(add) > self.hard {",
     "        if false {",
     [("wire", "per_client_byte_caps")], False),
    ("no-grace", f"{CRATE}/src/lanes.rs",
     "        if now.saturating_duration_since(since) >= self.grace {",
     "        if false {",
     [("wire", "per_client_byte_caps")], False),
    ("rescanning-reader", f"{PROTO}/src/ndjson.rs",
     "                self.scanned = pending;",
     "                self.scanned = 0;",
     [("acceptance", "a_50_mb_line")], False),
    ("metrics-queue-zero", f"{CRATE}/src/metrics.rs",
     '                "queueBytes": o.total(),',
     '                "queueBytes": 0,',
     [("wire", "hub_metrics_lists")], False),
    ("auth-not-checked", f"{CRATE}/src/server.rs",
     "Ok(Ok(Incoming::Msg(Msg::Auth(a)))) => auth::verify(",
     "Ok(Ok(Incoming::Msg(Msg::Auth(a)))) => true || auth::verify(",
     [("wire", "a_wrong_cookie")], False),
    ("no-pre-auth-cap", f"{CRATE}/src/server.rs",
     ".with_cap(Some(opts.pre_auth_cap));",
     ".with_cap(None);",
     [("wire", "too_much_before_hello")], False),
    ("over-cap-closes", f"{CRATE}/src/lanes.rs",
     "        if add > self.cap {\n",
     "        if false && add > self.cap {\n",
     [("wire", "a_result_over_the_cap")], False),
    ("window-served", f"{CRATE}/src/server.rs",
     "Ok(p) if hello.role != Role::Window => p.min(opts.protocol),",
     "Ok(p) => p.min(opts.protocol),",
     [("wire", "a_window_or_an_old_protocol")], False),
    ("no-too-large-bye", f"{CRATE}/src/reader.rs",
     "            bye: e.bye_code(),",
     "            bye: None,",
     [("wire", "too_much_before_hello")], False),
    ("agent-no-skip", f"{CRATE}/src/reader.rs",
     "                    self.skipping = !self.last_push_ended_a_line;",
     "                    self.skipping = false;",
     [("readers", "an_agent_line_over_the_limit")], False),
    ("reply-in-ignores-lane", f"{CRATE}/src/server.rs",
     "        self.reply_lane(Some(lane), id, r)",
     "        self.reply_lane(None, id, r)",
     [("wire", "a_large_page_answered_in_the_chat_lane")], False),
    ("doctor-no-stale", f"{CRATE}/src/doctor.rs",
     "        (Ok(false), true, false) => {",
     "        (Ok(false), true, false) if false => {",
     [("doctor", "a_killed_hub_leaves_a_stale_lock")], False),
    ("doctor-schema-always-ok", f"{CRATE}/src/doctor.rs",
     "        Some(s) if s == ours => Check::new(",
     "        Some(s) if s == ours || !s.is_empty() => Check::new(",
     [("doctor", "a_hub_from_another_build")], False),
    ("doctor-sidecars-ignored", f"{CRATE}/src/doctor.rs",
     "    if missing.is_empty() {",
     "    if missing.is_empty() || true {",
     [("doctor", "a_missing_sidecar")], False),
    ("doctor-v2-wrong-address", f"{CRATE}/src/doctor.rs",
     "    let mut c = ConnectOpts::v2_home(home, \"faustian-doctor\");",
     "    let mut c = ConnectOpts::v2_home(&home.join(\"elsewhere\"), \"faustian-doctor\");",
     [("doctor", "a_running_v2_hub")], False),
    ("pipe-not-first-instance", f"{CRATE}/src/listen.rs",
     "            let next = create(name, &sd, true).map_err(|e| {",
     "            let next = create(name, &sd, false).map_err(|e| {",
     [("wire", "the_pipe_is_first_instance")], True),
    ("pipe-dacl-everyone", f"{CRATE}/src/listen.rs",
     'let sddl = format!("D:P(A;;GA;;;{sid})");',
     'let sddl = format!("D:P(A;;GA;;;{sid})(A;;GA;;;WD)");',
     [("wire", "the_pipe_is_first_instance")], True),
]


def run_tests(tests):
    """True when every listed test passed."""
    for target, name in tests:
        cmd = ["cargo", "test", "--locked", "--release", "-p", "faustian-hub-wire",
               "--test", target, "--", name, "--include-ignored", "--test-threads=1"]
        try:
            r = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                               timeout=600)
        except subprocess.TimeoutExpired:
            # A hang is not a pass.
            return False, f"{target}::{name} timed out"
        ran = "running 0 tests" not in r.stdout
        if r.returncode != 0:
            return False, f"{target}::{name} failed"
        if not ran:
            return True, f"{target}::{name} ran no test (filter stale?)"
    return True, "all passed"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--only", default="")
    ap.add_argument("--list", action="store_true")
    # The ask-delay measurement needs a machine that is not starved of CPU (a CI runner); on a
    # loaded laptop drop it: its mutants are also caught by the deterministic wire tests.
    ap.add_argument("--no-ask-timing", action="store_true")
    a = ap.parse_args()
    only = set(filter(None, a.only.split(",")))
    win = os.name == "nt"
    if a.no_ask_timing:
        for i, m in enumerate(MUTANTS):
            MUTANTS[i] = m[:4] + ([t for t in m[4] if t != ("acceptance", "a_5_mb_body")],) + m[5:]
    if a.list:
        for m in MUTANTS:
            print(m[0])
        return 0

    # The unmutated tests must pass first, or every mutant would "die".
    base_tests = sorted({t for m in MUTANTS if (win or not m[5]) for t in m[4]})
    ok, why = run_tests(base_tests)
    if not ok:
        print(f"BASELINE FAILED: {why}")
        return 1
    print(f"baseline: {len(base_tests)} tests pass", flush=True)

    rows, bad = [], 0
    for name, path, old, new, tests, win_only in MUTANTS:
        if only and name not in only:
            continue
        if win_only and not win:
            rows.append((name, "skipped (Windows only)"))
            continue
        src = open(path, encoding="utf-8").read()
        if src.count(old) != 1:
            rows.append((name, f"STALE: the text is in {path} {src.count(old)} times"))
            bad += 1
            continue
        t0 = time.time()
        try:
            open(path, "w", encoding="utf-8", newline="").write(src.replace(old, new))
            survived, why = run_tests(tests)
        finally:
            open(path, "w", encoding="utf-8", newline="").write(src)
        if survived:
            rows.append((name, f"SURVIVED ({why})"))
            bad += 1
        else:
            rows.append((name, f"caught: {why} ({time.time() - t0:.0f} s)"))
        print(f"{rows[-1][0]}: {rows[-1][1]}", flush=True)
    width = max(len(r[0]) for r in rows)
    for name, verdict in rows:
        print(f"{name:<{width}}  {verdict}")
    caught = sum(1 for r in rows if r[1].startswith("caught"))
    print(f"\n{caught} caught, {bad} survived or stale, {len(rows) - caught - bad} skipped")
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a", encoding="utf-8") as f:
            f.write(f"### faustian-hub-wire mutants ({'Windows' if win else sys.platform})\n\n")
            f.write("| mutant | verdict |\n|---|---|\n")
            for name, verdict in rows:
                f.write(f"| {name} | {verdict} |\n")
            f.write(f"\n{caught} caught, {bad} survived or stale\n")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
