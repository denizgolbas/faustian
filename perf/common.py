"""Shared helpers for the perf lanes (T1 per PR, T2 nightly). Standard library only."""
import json
import statistics


def load_results(path):
    """A faustian-bench/1 file holds one result (an object) or several (an array)."""
    with open(path, encoding="utf-8") as f:
        data = json.load(f)
    return data if isinstance(data, list) else [data]


def metrics(path):
    """{(scenario, metric id): metric dict} of one result file."""
    out = {}
    for r in load_results(path):
        for m in r.get("metrics", []):
            out[(r["scenario"], m["id"])] = m
    return out


def median(values):
    return statistics.median(values)


def regressed(base, head, pct, min_abs):
    """True when head is more than pct % above base AND more than min_abs above it.

    The absolute floor keeps a 2 ms to 3 ms move of a tiny number from failing a gate on a noisy
    hosted runner; the gates are for real regressions.
    """
    if base <= 0:
        return False
    return head > base * (1 + pct / 100) and head - base > min_abs
