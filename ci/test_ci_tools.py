"""Self-tests for the CI tools in this folder. Run: python3 -m unittest discover -s ci"""
import datetime
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import flake_report  # noqa: E402
import no_test_check  # noqa: E402
import quarantine  # noqa: E402
import sleep_lint  # noqa: E402


class SleepLint(unittest.TestCase):
    def hits(self, path, text):
        return [n for n, _ in sleep_lint.scan_text(path, text)]

    def test_rust_test_code_is_flagged(self):
        self.assertEqual(self.hits("crates/a/tests/t.rs", "fn t() {\n std::thread::sleep(std::time::Duration::from_millis(5));\n}"), [2])
        self.assertEqual(self.hits("crates/a/tests/t.rs", "tokio::time::sleep(d).await;"), [1])
        self.assertEqual(self.hits("crates/a/tests/t.rs", "sleep(Duration::from_secs(1)).await;"), [1])
        self.assertEqual(self.hits("crates/a/tests/t.rs", "cx.background_executor().timer(Duration::from_millis(50)).await;"), [1])

    def test_rust_production_code_is_not(self):
        src = "fn run() { std::thread::sleep(d); }\n#[cfg(test)]\nmod t { fn x() { thread::sleep(d); } }\n"
        self.assertEqual(self.hits("crates/a/src/lib.rs", src), [3])

    def test_comments_and_condition_waits_pass(self):
        self.assertEqual(self.hits("crates/a/tests/t.rs", "// thread::sleep(x) is banned\ncx.run_until_parked();"), [])

    def test_js(self):
        self.assertEqual(self.hits("hub/x/a.test.js", "await new Promise(r => setTimeout(r, 50));"), [1])
        self.assertEqual(self.hits("hub/x/a.test.js", "await sleep(100);"), [1])
        self.assertEqual(self.hits("hub/x/a.test.js", "await waitFor(() => ready);"), [])


class NoTest(unittest.TestCase):
    def test_src_without_test_fails(self):
        src, ok = no_test_check.classify([("M", "crates/a/src/lib.rs")], lambda p: "+fn x() {}")
        self.assertFalse(ok)
        self.assertEqual(src, ["crates/a/src/lib.rs"])

    def test_test_file_passes(self):
        _, ok = no_test_check.classify([("M", "crates/a/src/lib.rs"), ("A", "crates/a/tests/t.rs")], lambda p: "")
        self.assertTrue(ok)

    def test_added_test_attribute_passes(self):
        _, ok = no_test_check.classify([("M", "crates/a/src/lib.rs")], lambda p: "+#[test]\n+fn t() {}")
        self.assertTrue(ok)

    def test_non_product_change_passes(self):
        _, ok = no_test_check.classify([("M", "README.md"), ("M", ".github/workflows/x.yml")], lambda p: "")
        self.assertTrue(ok)


class Quarantine(unittest.TestCase):
    TEXT = '[[test]]\nname = "a::b::flaky"\nowner = "someone"\nsince = "2026-12-20"\nreason = "x"\n'

    def test_parse_and_filters(self):
        e = quarantine.parse(self.TEXT)
        self.assertEqual(quarantine.expr(e), "test(=a::b::flaky)")
        self.assertEqual(quarantine.check(e, datetime.date(2026, 12, 25), True), [])
        self.assertEqual(quarantine.one("crate::bin a::b"), "(binary_id(=crate::bin) & test(=a::b))")

    def test_expiry_and_limits(self):
        e = quarantine.parse(self.TEXT)
        self.assertEqual(quarantine.check(e, datetime.date(2026, 12, 25), False), [])
        self.assertEqual(len(quarantine.check(e, datetime.date(2026, 12, 28), True)), 1)
        many = quarantine.parse(self.TEXT * 11)
        self.assertTrue(any("limit" in x for x in quarantine.check(many, datetime.date(2026, 12, 25), False)))

    def test_missing_owner_and_gate_item(self):
        e = quarantine.parse('[[test]]\nname = "a::flaky"\nsince = "2026-12-25"\nreason = "x"\n')
        self.assertTrue(any("owner" in x for x in quarantine.check(e, datetime.date(2026, 12, 25), False)))
        e = quarantine.parse(self.TEXT)
        self.assertTrue(any("acceptance" in x for x in quarantine.check(e, datetime.date(2026, 12, 25), False, "proof: a::b::flaky")))


class Flake(unittest.TestCase):
    XML = ('<testsuites><testsuite name="x"><testcase name="steady" classname="c"/>'
           '<testcase name="wobbly" classname="c"><flakyFailure message="boom" type="t"/></testcase>'
           '</testsuite></testsuites>')

    def test_detects_only_retried_passes(self):
        with tempfile.NamedTemporaryFile("w", suffix=".xml", delete=False) as f:
            f.write(self.XML)
        found = flake_report.flaky_tests([f.name])
        os.unlink(f.name)
        self.assertEqual([x["test"] for x in found], ["c wobbly"])
        self.assertIn("`c wobbly`", flake_report.render(found, "t"))


if __name__ == "__main__":
    unittest.main()
