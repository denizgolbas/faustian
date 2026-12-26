"""Self-tests for the CI tools in this folder. Run: python3 -m unittest discover -s ci

The tools are also run as programs (exit code and output) in throw-away git repositories, so the
main() paths and the allow-list check are covered, not only the helper functions.
"""
import datetime
import json
import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import flake_report  # noqa: E402
import no_test_check as ntc  # noqa: E402
import quarantine  # noqa: E402
import sleep_lint  # noqa: E402
import changed_tests  # noqa: E402


def run(script, *args, cwd, env=None):
    e = dict(os.environ, **(env or {}))
    return subprocess.run([sys.executable, os.path.join(HERE, script), *args], cwd=cwd, env=e,
                          capture_output=True, text=True)


class Repo:
    """A throw-away git repo with a base commit on branch main and helpers to change it."""

    def __init__(self, files):
        self.d = tempfile.mkdtemp(prefix="ci-tools-")
        self.git("init", "-q", "-b", "main")
        self.git("config", "user.email", "t@example.invalid")
        self.git("config", "user.name", "t")
        self.write(files)
        self.git("add", "-A")
        self.git("commit", "-qm", "base")

    def git(self, *a):
        return subprocess.run(["git", *a], cwd=self.d, check=True, capture_output=True, text=True).stdout

    def write(self, files):
        for p, t in files.items():
            full = os.path.join(self.d, p)
            os.makedirs(os.path.dirname(full), exist_ok=True)
            with open(full, "w") as f:
                f.write(t)

    def remove(self, p):
        os.remove(os.path.join(self.d, p))

    def commit(self):
        self.git("add", "-A")
        self.git("commit", "-qm", "change")


class SleepLintScan(unittest.TestCase):
    def hits(self, path, text):
        return [n for n, _ in sleep_lint.scan_text(path, text)]

    def test_rust_forms(self):
        for line in [
            "std::thread::sleep(std::time::Duration::from_millis(5));",
            "tokio::time::sleep(d).await;",
            "sleep(Duration::from_secs(1)).await;",
            "cx.background_executor().timer(Duration::from_millis(50)).await;",
            "cx.background_executor().timer(WAIT).await;",
            "smol::Timer::after(d).await;",
        ]:
            self.assertEqual(self.hits("crates/a/tests/t.rs", line), [1], line)

    def test_renamed_and_imported_sleep(self):
        self.assertEqual(self.hits("crates/a/tests/t.rs", "use std::thread::sleep;\nfn t() { sleep(DELAY); }"), [2])
        self.assertEqual(self.hits("crates/a/tests/t.rs", "use std::thread::sleep as nap;\nfn t() { nap(d); }"), [2])
        self.assertEqual(self.hits("crates/a/tests/t.rs", "use tokio::time::{sleep, Duration};\nasync fn t() { sleep(d).await; }"), [2])

    def test_sleep_ok_marker_rules(self):
        f = "crates/a/tests/t.rs"
        S = "tokio::time::sleep(d).await;"
        ok = "sleep-ok: the fake server throttles on purpose"
        # valid: end of the same line, or a comment line of its own directly above
        self.assertEqual(self.hits(f, f"{S} // {ok}"), [])
        self.assertEqual(self.hits(f, f"// {ok}\n{S}"), [])
        self.assertEqual(self.hits(f, f"    /* {ok} */\n{S}"), [])
        # reason: at least 8 characters and two words with letters
        self.assertEqual(self.hits(f, f"// sleep-ok:\n{S}"), [2])
        self.assertEqual(self.hits(f, f"// sleep-ok: abcdefg\n{S}"), [2])
        self.assertEqual(self.hits(f, f"// sleep-ok: xxxxxxxx\n{S}"), [2])
        self.assertEqual(self.hits(f, f"// sleep-ok: 1234 5678\n{S}"), [2])
        self.assertEqual(self.hits(f, f"// sleep-ok: ab cdef\n{S}"), [2])  # 7 characters
        self.assertEqual(self.hits(f, f"// sleep-ok: ab cdefg\n{S}"), [])  # 8
        # a blank line between, or a marker below, does not count
        self.assertEqual(self.hits(f, f"// {ok}\n\n{S}"), [3])
        self.assertEqual(self.hits(f, f"{S}\n// {ok}"), [1])
        # a marker at the end of a sleep line does not cover the sleep below it
        self.assertEqual(self.hits(f, f"{S} // {ok}\n{S}"), [2])
        # a marker inside a string literal is no marker
        self.assertEqual(self.hits(f, f'let s = "// {ok}"; {S}'), [1])
        self.assertEqual(self.hits(f, f'let s = "// {ok}";\n{S}'), [2])
        self.assertEqual(self.hits(f, f'{S} let s = "x"; // {ok}'), [])

    def test_block_comment_does_not_hide_a_sleep(self):
        f = "crates/a/tests/t.rs"
        T = "std::thread::sleep(d);"
        ok = "sleep-ok: throttle on purpose"
        self.assertEqual(self.hits(f, T), [1])
        self.assertEqual(self.hits(f, f"/* x */ {T}"), [1])
        self.assertEqual(self.hits(f, f"/**/{T}"), [1])
        self.assertEqual(self.hits(f, f"/* {ok} */ {T}"), [1])  # a marker before the code is not at its end
        self.assertEqual(self.hits(f, f"/* {ok} */ std::thread::sleep(a);\n{T}"), [1, 2])
        self.assertEqual(self.hits(f, f"{T} /* {ok} */"), [])
        self.assertEqual(self.hits(f, f"/* {ok} */\n{T}"), [])
        # a block comment over several lines hides nothing after its end
        self.assertEqual(self.hits(f, f"/* a\n b */ {T}"), [2])
        self.assertEqual(self.hits(f, f"/* {ok}\n*/ {T}"), [])  # the comment-only line above carries it
        self.assertEqual(self.hits(f, f"/* {T}\n still comment */"), [])
        self.assertEqual(self.hits("hub/x/a.test.js", "/* x */ await new Promise(r => setTimeout(r, 50));"), [1])

    def test_scope(self):
        src = "fn run() { std::thread::sleep(d); }\n#[cfg(test)]\nmod t { fn x() { thread::sleep(d); } }\n"
        self.assertEqual(self.hits("crates/a/src/lib.rs", src), [3])
        src = "fn run() { std::thread::sleep(d); }\n#[cfg(all(test, unix))]\nmod t { fn x() { thread::sleep(d); } }\n"
        self.assertEqual(self.hits("crates/a/src/lib.rs", src), [3])
        self.assertEqual(self.hits("crates/a/src/lib.rs", '#[cfg(feature = "test-hooks")]\nfn x() { thread::sleep(d); }'), [])
        self.assertEqual(self.hits("crates/a/src/lib.rs", "#[cfg(not(test))]\nfn x() { thread::sleep(d); }"), [])
        self.assertEqual(self.hits("crates/a/src/test_util.rs", "fn w() { thread::sleep(d); }"), [1])

    def test_comments_and_condition_waits_pass(self):
        self.assertEqual(self.hits("crates/a/tests/t.rs", "// thread::sleep(x) is banned\ncx.run_until_parked();"), [])

    def test_js(self):
        for line in ["await new Promise(r => setTimeout(r, 50));", "await sleep(100);", "setTimeout(r, DELAY);"]:
            self.assertEqual(self.hits("hub/x/a.test.js", line), [1], line)
        self.assertEqual(self.hits("hub/x/a.test.js", "await waitFor(() => ready);"), [])
        self.assertEqual(self.hits("hub/x/helpers.js", "await sleep(10);"), [1])


class SleepLintMain(unittest.TestCase):
    def test_sleep_ok_markers_are_listed(self):
        r = Repo({"crates/a/tests/t.rs": "fn t() {}\n"})
        r.git("branch", "base")
        r.write({"crates/a/tests/t.rs": "fn t() {\n    // sleep-ok: the fake server paces on purpose\n    tokio::time::sleep(d).await;\n}\n"})
        r.commit()
        out = run("sleep_lint.py", "--root", r.d, "--base", "base", cwd=r.d)
        self.assertEqual(out.returncode, 0, out.stdout)
        self.assertIn("sleep-ok markers honoured: 1", out.stdout)
        self.assertIn("crates/a/tests/t.rs:3: the fake server paces on purpose", out.stdout)
        self.assertIn("sleep-ok markers added by this change: 1", out.stdout)
        # the same marker already on the base is listed but not "added"
        r.git("branch", "base2")
        out = run("sleep_lint.py", "--root", r.d, "--base", "base2", cwd=r.d)
        self.assertIn("sleep-ok markers added by this change: 0", out.stdout)

    def test_exit_codes_and_allowlist(self):
        r = Repo({"crates/a/tests/t.rs": "fn t() { cx.run_until_parked(); }\n", "ci/sleep-allowlist.txt": "# none\n"})
        self.assertEqual(run("sleep_lint.py", "--root", r.d, cwd=r.d).returncode, 0)
        r.write({"crates/a/tests/t.rs": "fn t() { std::thread::sleep(d); }\n"})
        r.commit()
        out = run("sleep_lint.py", "--root", r.d, cwd=r.d)
        self.assertEqual(out.returncode, 1)
        self.assertIn("crates/a/tests/t.rs:1", out.stdout)
        # allow-listed file passes; a longer path with the same prefix does not
        r.write({"crates/a/tests/t.rs.rs": "fn t() { std::thread::sleep(d); }\n", "ci/sleep-allowlist.txt": "crates/a/tests/t.rs  # carried over\n"})
        r.commit()
        out = run("sleep_lint.py", "--root", r.d, cwd=r.d)
        self.assertEqual(out.returncode, 1)
        self.assertIn("t.rs.rs:1", out.stdout)
        self.assertNotIn("tests/t.rs:", out.stdout)

    def test_allowlist_may_not_grow(self):
        r = Repo({"crates/a/tests/t.rs": "fn t() {}\n", "ci/sleep-allowlist.txt": "# none\n"})
        r.git("branch", "base")
        r.write({"crates/a/tests/t.rs": "fn t() { std::thread::sleep(d); }\n", "ci/sleep-allowlist.txt": "crates/a/tests/t.rs\n"})
        r.commit()
        out = run("sleep_lint.py", "--root", r.d, "--base", "base", cwd=r.d)
        self.assertEqual(out.returncode, 1)
        self.assertIn("new allow-list entry", out.stdout)
        r.git("branch", "base2")
        r.write({"ci/sleep-allowlist.txt": "# none\n", "crates/a/tests/t.rs": "fn t() {}\n"})
        r.commit()
        self.assertEqual(run("sleep_lint.py", "--root", r.d, "--base", "base2", cwd=r.d).returncode, 0)

    def test_first_introduction_of_the_list_is_not_growth(self):
        r = Repo({"crates/a/tests/t.rs": "fn t() {}\n"})
        r.git("branch", "base")
        r.write({"ci/sleep-allowlist.txt": "crates/a/tests/t.rs\n"})
        r.commit()
        self.assertEqual(run("sleep_lint.py", "--root", r.d, "--base", "base", cwd=r.d).returncode, 0)


T_OLD = "#[test]\nfn adds() { assert_eq!(1 + 1, 2); }\n"


class NoTestUnits(unittest.TestCase):
    def rt(self, path, text):
        return ntc.rust_tests(path, text)

    def test_counts_real_functions_only(self):
        self.assertEqual(list(self.rt("crates/a/src/lib.rs", T_OLD)), [("crates/a/src/lib.rs", "adds")])
        self.assertEqual(self.rt("crates/a/src/lib.rs", "// #[test]\nfn x() {}\n/* #[test]\nfn y() {} */"), {})
        self.assertEqual(self.rt("crates/a/src/lib.rs", 'const S: &str = "#[test] fn z() {}";'), {})
        self.assertEqual(list(self.rt("crates/a/src/lib.rs", "#[tokio::test]\nasync fn w() {}")), [("crates/a/src/lib.rs", "w")])
        self.assertEqual(list(self.rt("crates/a/src/lib.rs", "proptest! {\n #[test]\n fn p(x in 0..5) { assert!(x < 5); }\n}")),
                         [("crates/a/src/lib.rs", "p")])

    def test_harness_false_file_counts_once_and_empty_file_not_at_all(self):
        self.assertEqual(list(self.rt("crates/a/tests/render.rs", "fn main() { run(); }")), [("crates/a/tests/render.rs", "(whole file)")])
        self.assertEqual(self.rt("crates/a/tests/empty.rs", "\n// nothing\n"), {})

    def test_body_change_is_a_change(self):
        a = self.rt("p.rs", "#[test]\nfn t() { assert_eq!(1, 1); }")
        b = self.rt("p.rs", "#[test]\nfn t() { assert_eq!(1, 2); }")
        self.assertNotEqual(a, b)


def base_repo():
    return Repo({
        "crates/a/src/lib.rs": "pub fn f() -> u32 { 1 }\n",
        "crates/a/tests/t.rs": T_OLD,
        "crates/b/src/lib.rs": "pub fn g() {}\n",
        "crates/b/tests/t.rs": T_OLD,
        "hub/x/index.js": "exports.a = 1;\n",
        "hub/x/x.test.js": "test('works', () => {});\n",
    })


class NoTestMain(unittest.TestCase):
    def check(self, r, *extra, env=None):
        r.git("branch", "-f", "base", "HEAD~1")
        return run("no_test_check.py", "--base", "base", *extra, cwd=r.d, env=env)

    def branch(self, change):
        r = base_repo()
        r.write(change)
        return r

    def test_pass_new_test_in_same_crate(self):
        r = self.branch({"crates/a/src/lib.rs": "pub fn f() -> u32 { 2 }\n", "crates/a/tests/t.rs": T_OLD + "#[test]\nfn more() {}\n"})
        r.commit()
        out = self.check(r)
        self.assertEqual(out.returncode, 0, out.stdout)

    def test_pass_inline_test_added_to_source(self):
        r = self.branch({"crates/a/src/lib.rs": "pub fn f() -> u32 { 2 }\n#[cfg(test)]\nmod t { #[test]\nfn n() {} }\n"})
        r.commit()
        self.assertEqual(self.check(r).returncode, 0)

    def test_fail_source_only(self):
        r = self.branch({"crates/a/src/lib.rs": "pub fn f() -> u32 { 2 }\n"})
        r.commit()
        out = self.check(r)
        self.assertEqual(out.returncode, 1)
        self.assertIn("crates/a", out.stdout)

    def test_fail_deleted_test_file(self):
        r = self.branch({"crates/a/src/lib.rs": "pub fn f() -> u32 { 2 }\n"})
        r.remove("crates/a/tests/t.rs")
        r.commit()
        out = self.check(r)
        self.assertEqual(out.returncode, 1)
        self.assertIn("removed", out.stdout)

    def test_fail_empty_test_file(self):
        r = self.branch({"crates/a/src/lib.rs": "pub fn f() -> u32 { 2 }\n", "crates/a/tests/empty.rs": "\n"})
        r.commit()
        self.assertEqual(self.check(r).returncode, 1)

    def test_fail_test_in_another_crate(self):
        r = self.branch({"crates/a/src/lib.rs": "pub fn f() -> u32 { 2 }\n", "crates/b/tests/t.rs": T_OLD + "#[test]\nfn more() {}\n"})
        r.commit()
        self.assertEqual(self.check(r).returncode, 1)

    def test_fail_commented_test(self):
        r = self.branch({"crates/a/src/lib.rs": "pub fn f() -> u32 { 2 }\n// #[test]\n// fn nope() {}\n"})
        r.commit()
        self.assertEqual(self.check(r).returncode, 1)

    def test_fail_weakened_test_removed_from_file(self):
        r = self.branch({"crates/a/src/lib.rs": "pub fn f() -> u32 { 2 }\n", "crates/a/tests/t.rs": "#[test]\nfn other() {}\n"})
        r.commit()
        out = self.check(r)
        self.assertEqual(out.returncode, 1)
        self.assertIn("removed", out.stdout)

    def test_hub_js(self):
        r = self.branch({"hub/x/index.js": "exports.a = 2;\n"})
        r.commit()
        self.assertEqual(self.check(r).returncode, 1)
        r.write({"hub/x/x.test.js": "test('works', () => {});\ntest('more', () => {});\n"})
        r.commit()
        self.assertEqual(self.check(r).returncode, 0)

    def test_deleted_source_alone_is_not_a_source_change(self):
        r = self.branch({})
        r.remove("crates/b/src/lib.rs")
        r.commit()
        self.assertEqual(self.check(r).returncode, 0)

    def test_no_product_change(self):
        r = self.branch({"README.md": "x\n"})
        r.commit()
        out = self.check(r)
        self.assertEqual(out.returncode, 0)
        self.assertIn("no product source", out.stdout)

    def test_label_waives_only_with_reason(self):
        r = self.branch({"crates/a/src/lib.rs": "pub fn f() -> u32 { 2 }\n"})
        r.commit()
        self.assertEqual(self.check(r, "--label-by-human", env={"PR_BODY": "nothing"}).returncode, 1)
        self.assertEqual(self.check(r, "--label-by-human", env={"PR_BODY": "x\nNo-test reason: doc only\n"}).returncode, 0)
        self.assertEqual(self.check(r, env={"PR_BODY": "No-test reason: doc only"}).returncode, 1)


class QuarantineTool(unittest.TestCase):
    TEXT = '[[test]]\nname = "a::b::flaky"\nowner = "someone"\nsince = "2026-12-20"\nreason = "x"\n'
    TODAY = datetime.date(2026, 12, 25)

    def root(self, text, acceptance=""):
        d = tempfile.mkdtemp(prefix="ci-q-")
        os.makedirs(os.path.join(d, "acceptance"))
        for name, body in (("quarantine.toml", text), ("acceptance/p.yaml", acceptance)):
            if body is not None:
                with open(os.path.join(d, name), "w") as f:
                    f.write(body)
        return d

    def prog(self, d, *a):
        return run("quarantine.py", *a, cwd=d, env={"QUARANTINE_ROOT": d})

    def test_parse_and_filters(self):
        e = quarantine.parse(self.TEXT)
        self.assertEqual(quarantine.expr(e), "test(=a::b::flaky)")
        self.assertEqual(quarantine.one("crate::bin a::b"), "(binary_id(=crate::bin) & test(=a::b))")

    def test_skip_and_only_commands(self):
        d = self.root(self.TEXT)
        self.assertEqual(self.prog(d, "skip").stdout.strip(), "not (test(=a::b::flaky))")
        self.assertEqual(self.prog(d, "only").stdout.strip(), "(test(=a::b::flaky))")
        d = self.root("# empty\n")
        self.assertEqual(self.prog(d, "skip").stdout.strip(), "all()")
        self.assertEqual(self.prog(d, "only").stdout.strip(), "none()")
        d = self.root(None)
        self.assertEqual(self.prog(d, "skip").stdout.strip(), "all()")

    def test_check_command_exit_codes(self):
        old = self.TEXT.replace("2026-12-20", "2020-01-01")
        self.assertEqual(self.prog(self.root(old), "check").returncode, 0)
        out = self.prog(self.root(old), "check", "--expire")
        self.assertEqual(out.returncode, 1)
        self.assertIn("limit 7", out.stdout)
        self.assertEqual(self.prog(self.root("[[test]]\nname = \"x\"\n"), "check").returncode, 1)
        self.assertEqual(self.prog(self.root("garbage line\n"), "check").returncode, 1)
        out = self.prog(self.root(self.TEXT.replace("2026-12-20", "2999-01-01")), "check")
        self.assertIn("future", out.stdout)
        out = self.prog(self.root(self.TEXT * 2), "check")
        self.assertIn("twice", out.stdout)
        out = self.prog(self.root(self.TEXT.replace("2026-12-20", "2999-01-01"), "proof: a::b::flaky"), "check")
        self.assertIn("acceptance", out.stdout)

    def test_limits(self):
        e = quarantine.parse(self.TEXT)
        self.assertEqual(quarantine.check(e, self.TODAY, True), [])
        self.assertEqual(len(quarantine.check(e, datetime.date(2026, 12, 28), True)), 1)
        self.assertTrue(any("limit" in x for x in quarantine.check(quarantine.parse(self.TEXT * 11), self.TODAY, False)))

    def test_report_rows_and_files(self):
        d = self.root(self.TEXT + '\n[[test]]\nname = "bin a::ok"\nowner = "o"\nsince = "2026-12-24"\nreason = "r"\n')
        x = os.path.join(d, "j.xml")
        open(x, "w").write('<testsuites><testsuite><testcase classname="bin" name="a::ok"/>'
                           '<testcase classname="c" name="a::b::flaky"><failure message="m"/></testcase></testsuite></testsuites>')
        out = os.path.join(d, "out")
        summ = os.path.join(d, "summary.md")
        r = run("quarantine.py", "report", out, x, cwd=d, env={"QUARANTINE_ROOT": d, "GITHUB_STEP_SUMMARY": summ})
        self.assertEqual(r.returncode, 0, r.stderr)
        rows = {r["name"]: r for r in json.load(open(os.path.join(out, "quarantine.json")))}
        self.assertEqual(rows["a::b::flaky"]["status"], "FAIL")
        self.assertEqual(rows["bin a::ok"]["status"], "pass")
        self.assertTrue(os.path.getsize(summ) > 0)
        r = run("quarantine.py", "report", out, os.path.join(d, "missing.xml"), cwd=d, env={"QUARANTINE_ROOT": d})
        self.assertIn("not run", r.stdout)


class FlakeReport(unittest.TestCase):
    XML = ('<testsuites><testsuite name="x"><testcase name="steady" classname="c"/>'
           '<testcase name="wobbly" classname="c"><flakyFailure message="boom" type="t"/></testcase>'
           '<testcase name="err" classname="c"><flakyError message="bang" type="t"/></testcase>'
           '</testsuite></testsuites>')

    def test_detects_only_retried_passes_and_writes_outputs(self):
        d = tempfile.mkdtemp(prefix="ci-f-")
        x = os.path.join(d, "j.xml")
        open(x, "w").write(self.XML)
        found = flake_report.flaky_tests([x])
        self.assertEqual([f["test"] for f in found], ["c err", "c wobbly"])
        summ = os.path.join(d, "s.md")
        r = run("flake_report.py", os.path.join(d, "out"), x, cwd=d, env={"GITHUB_STEP_SUMMARY": summ, "FLAKE_LABEL": "lane"})
        self.assertEqual(r.returncode, 0)
        self.assertIn("`c wobbly`", open(summ).read())
        self.assertEqual(len(json.load(open(os.path.join(d, "out", "flaky.json")))), 2)
        self.assertEqual(run("flake_report.py", cwd=d).returncode, 2)


class ChangedTests(unittest.TestCase):
    MANIFEST = '[package]\nname = "a-crate"\n'
    BASE = (
        "fn helper() -> u32 { 1 }\n"
        "\n"
        "#[test]\n"
        "fn kept() {\n"
        "    assert_eq!(helper(), 1);\n"
        "}\n"
        "\n"
        "#[tokio::test]\n"
        "async fn braces_in_strings() {\n"
        "    let s = \"}}}\"; // }\n"
        "    let c = '}';\n"
        "    /* } */\n"
        "    assert_eq!(s.len(), 3);\n"
        "}\n"
    )

    def repo(self, extra=None):
        files = {"crates/a/Cargo.toml": self.MANIFEST, "crates/a/tests/t.rs": self.BASE,
                 "crates/own/Cargo.toml": '[package]\nname = "own"\n[workspace]\n',
                 "crates/own/tests/t.rs": "#[test]\nfn alone() {}\n"}
        files.update(extra or {})
        return Repo(files)

    def run_on(self, r):
        out = run("changed_tests.py", "main", cwd=r.d)
        self.assertEqual(out.returncode, 0, out.stderr)
        return out

    def picked(self, r):
        return self.run_on(r).stdout.strip()

    def pr(self, files, extra=None, remove=()):
        r = self.repo(extra)
        r.git("checkout", "-qb", "pr")
        for p in remove:
            r.remove(p)
        r.write(files)
        r.commit()
        return r

    def test_finds_tests_and_their_ends(self):
        self.assertEqual([t[0] for t in changed_tests.tests_in(self.BASE)], ["kept", "braces_in_strings"])
        self.assertEqual(changed_tests.tests_in(self.BASE)[1][1:], (8, 14))

    def test_nothing_changed_gives_nothing_and_says_why(self):
        out = self.run_on(self.pr({"crates/a/src/lib.rs": "pub fn x() {}\n"}))
        self.assertEqual(out.stdout.strip(), "")
        self.assertIn("crates/a/src/lib.rs: has no tests", out.stderr)
        self.assertIn("no test changed: the stress steps are skipped", out.stderr)

    def test_no_rust_change_says_why(self):
        out = self.run_on(self.pr({"README.md": "x\n"}))
        self.assertEqual(out.stdout.strip(), "")
        self.assertIn("no .rs file under crates/ changed", out.stderr)

    def test_a_changed_body_is_picked_and_only_it(self):
        r = self.pr({"crates/a/tests/t.rs": self.BASE.replace("s.len(), 3", "s.len(), 3 + 0")})
        self.assertEqual(self.picked(r), "(package(a-crate) & test(/(^|::)braces_in_strings$/))")

    def test_a_changed_string_counts(self):
        r = self.pr({"crates/a/tests/t.rs": self.BASE.replace('"}}}"', '"}} }"')})
        self.assertEqual(self.picked(r), "(package(a-crate) & test(/(^|::)braces_in_strings$/))")

    def test_a_new_test_is_picked(self):
        r = self.pr({"crates/a/tests/t.rs": self.BASE + "\n#[test]\nfn added() {\n    kept();\n}\n"})
        self.assertEqual(self.picked(r), "(package(a-crate) & test(/(^|::)added$/))")

    def test_a_comment_or_spacing_change_alone_picks_nothing(self):
        out = self.run_on(self.pr({"crates/a/tests/t.rs": self.BASE
                                   .replace("// }", "// } a new comment")
                                   .replace("/* } */", "/* } */\n    // another")
                                   .replace("assert_eq!(helper(), 1);", "assert_eq!( helper(),  1 );")}))
        self.assertEqual(out.stdout.strip(), "")
        self.assertIn("none of its 2 tests changed beyond comments or spacing", out.stderr)

    def test_a_deleted_test_is_gone(self):
        r = self.pr({"crates/a/tests/t.rs": self.BASE.split("#[tokio::test]")[0]})
        self.assertEqual(self.picked(r), "")

    def test_a_renamed_test_is_picked_by_its_new_name(self):
        r = self.pr({"crates/a/tests/t.rs": self.BASE.replace("fn kept()", "fn kept_again()")})
        self.assertEqual(self.picked(r), "(package(a-crate) & test(/(^|::)kept_again$/))")

    def test_a_moved_file_keeps_its_unchanged_tests_out(self):
        r = self.pr({"crates/a/tests/u.rs": self.BASE}, remove=["crates/a/tests/t.rs"])
        self.assertEqual(self.picked(r), "")

    def test_a_helper_change_takes_every_test_of_its_file(self):
        out = self.run_on(self.pr({"crates/a/tests/t.rs": self.BASE.replace("{ 1 }", "{ 2 - 1 }")}))
        self.assertEqual(out.stdout.strip(), "(package(a-crate) & test(/(^|::)braces_in_strings$/))"
                         " | (package(a-crate) & test(/(^|::)kept$/))")
        self.assertIn("all 2 of its tests taken", out.stderr)

    LIB = ("pub fn shown() -> u32 { 1 }\n\n#[cfg(test)]\nmod tests {\n    fn helper() -> u32 { 1 }\n\n"
           "    #[test]\n    fn one() {\n        assert_eq!(super::shown(), helper());\n    }\n\n"
           "    #[test]\n    fn two() {}\n}\n")

    def test_a_helper_in_a_test_module_takes_its_tests_but_product_code_does_not(self):
        lib = {"crates/a/src/lib.rs": self.LIB}
        r = self.pr({"crates/a/src/lib.rs": self.LIB.replace("    fn helper() -> u32 { 1 }", "    fn helper() -> u32 { 0 + 1 }")}, lib)
        self.assertEqual(self.picked(r), "(package(a-crate) & test(/(^|::)one$/))"
                         " | (package(a-crate) & test(/(^|::)two$/))")
        r = self.pr({"crates/a/src/lib.rs": self.LIB.replace("shown() -> u32 { 1 }", "shown() -> u32 { 0 + 1 }")}, lib)
        self.assertEqual(self.picked(r), "")

    def test_a_crate_that_is_its_own_workspace_is_left_out(self):
        out = self.run_on(self.pr({"crates/own/tests/t.rs": "#[test]\nfn alone() { let _ = 1; }\n"}))
        self.assertEqual(out.stdout.strip(), "")
        self.assertIn("not in the root workspace", out.stderr)

if __name__ == "__main__":
    unittest.main()
