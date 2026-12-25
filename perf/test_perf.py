"""Tests for the perf gates. Run: python3 -I -m unittest discover -s perf (from the repo root)."""
import contextlib
import io
import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(__file__))
import compare_wall  # noqa: E402
import kit_time_gate  # noqa: E402
import t2_history  # noqa: E402


def result(scenario, metric, p50, p95=None, gate=None, passed=None):
    m = {"id": metric, "budget": "B1", "unit": "ms", "n": 3, "p50": p50, "p95": p95 or p50, "max": p50}
    if gate is not None:
        m["gate"], m["pass"] = gate, passed
    return {"schema": "faustian-bench/1", "scenario": scenario, "metrics": [m]}


def write(d, name, data):
    p = os.path.join(d, name)
    with open(p, "w", encoding="utf-8") as f:
        json.dump(data, f)
    return p


def run(mod, args):
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        rc = mod.main(args)
    return rc, out.getvalue()


class Gates(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.d = self.tmp.name

    def tearDown(self):
        self.tmp.cleanup()

    def test_wall_fails_above_50_percent(self):
        b = write(self.d, "b.json", result("start-cold", "start_ms", 100))
        h = write(self.d, "h.json", result("start-cold", "start_ms", 151))
        self.assertEqual(run(compare_wall, [b, h])[0], 1)

    def test_wall_passes_at_50_percent_and_ignores_tiny_moves(self):
        b = write(self.d, "b.json", result("start-cold", "start_ms", 100))
        h = write(self.d, "h.json", result("start-cold", "start_ms", 150))
        self.assertEqual(run(compare_wall, [b, h])[0], 0)
        b = write(self.d, "b2.json", result("x", "m", 2))
        h = write(self.d, "h2.json", result("x", "m", 6))  # +200 %, but only 4 ms
        self.assertEqual(run(compare_wall, [b, h])[0], 0)

    def test_wall_fails_on_a_missed_budget_gate(self):
        b = write(self.d, "b.json", result("s", "m", 100))
        h = write(self.d, "h.json", result("s", "m", 100, p95=400, gate=300, passed=False))
        self.assertEqual(run(compare_wall, [b, h])[0], 1)

    def test_t2_budget_breach_fails_without_history(self):
        c = write(self.d, "c.json", [result("s", "m", 400, gate=300, passed=False)])
        self.assertEqual(run(t2_history, [c])[0], 1)

    def test_t2_plus_10_percent_against_the_rolling_median(self):
        prev = [write(self.d, f"p{i}.json", result("s", "m", v)) for i, v in enumerate([100, 100, 104, 100])]
        ok = write(self.d, "ok.json", result("s", "m", 110))
        bad = write(self.d, "bad.json", result("s", "m", 111))
        self.assertEqual(run(t2_history, [ok, "--history", *prev, "--min-abs", "0"])[0], 0)
        self.assertEqual(run(t2_history, [bad, "--history", *prev, "--min-abs", "0"])[0], 1)

    def test_t2_window_uses_only_the_last_nights(self):
        old = write(self.d, "old.json", result("s", "m", 1000))
        new = [write(self.d, f"n{i}.json", result("s", "m", 100)) for i in range(7)]
        cur = write(self.d, "c.json", result("s", "m", 105))
        self.assertEqual(run(t2_history, [cur, "--history", old, *new, "--min-abs", "0"])[0], 0)

    def test_kit_time_gate(self):
        for side, ns in (("base", 100.0), ("head", 160.0)):
            p = os.path.join(self.d, side, "scen", "new")
            os.makedirs(p)
            with open(os.path.join(p, "estimates.json"), "w", encoding="utf-8") as f:
                json.dump({"median": {"point_estimate": ns}}, f)
        rc, _ = run(kit_time_gate, [os.path.join(self.d, "base"), os.path.join(self.d, "head")])
        self.assertEqual(rc, 1)
        rc, _ = run(kit_time_gate, [os.path.join(self.d, "base"), os.path.join(self.d, "head"), "--pct", "60"])
        self.assertEqual(rc, 0)  # +60 % is not above a 60 % gate


if __name__ == "__main__":
    unittest.main()
