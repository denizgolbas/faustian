#!/usr/bin/env python3
"""z68jk3 (ED-S4-14): the median of N runs and the worst value, for every number of s4-measure.

    python3 -I scripts/s4-median.py <dir>          <dir>/<run>/... one directory per run
    python3 -I scripts/s4-median.py --self-test

Every file found under every run directory (by path relative to the run) is put together:

- `*.jsonl`: one JSON object per line. The string fields and `mib` name a group; `run` is
  dropped; every other number is a value. Per run the values of a group are reduced to their
  median (a run may hold several lines of a group, e.g. open_mem's 5 children), then the median
  of the run medians is given, with the worst (largest) value of all lines next to it. A list of
  numbers (repeated tries inside a run) adds each of its numbers to the run's values.
- other text files (`*.md`, `*.txt`): the lines of Markdown tables (`|...`) are matched across
  runs by position; when a line has as many numbers in every run, each number becomes
  `median [worst]` (worst = largest); if its words differ (a "yes" in one run, a "no" in
  another) run 1's words are kept and the line is marked. A line with a different count of
  numbers is given as run 1 wrote it, marked. Text outside tables is given from run 1.

"Worst" is always the largest value: right for times and memory, which is what the report rules
on; for counts that do not change between runs it is the same number. Standard library only.
"""

import json
import re
import statistics
import sys
import tempfile
from pathlib import Path

NUM = re.compile(r"-?\d+(?:\.\d+)?")
ID_NUMBERS = {"mib"}


def fmt(x, like):
    """`x` with as many decimals as the input token `like`."""
    decimals = len(like.split(".")[1]) if "." in like else 0
    return f"{x:.{decimals}f}"


def jsonl(files):
    """files: one Path per run. Returns Markdown lines."""
    groups = {}  # key -> field -> [ [values of run 0], [values of run 1], ... ]
    order = []
    for r, path in enumerate(files):
        for line in path.read_text().splitlines():
            line = line.strip()
            if not line.startswith("{"):
                continue
            obj = json.loads(line)
            key = tuple(
                (k, v)
                for k, v in obj.items()
                if isinstance(v, str) or k in ID_NUMBERS
            )
            if key not in groups:
                groups[key] = {}
                order.append(key)
            for k, v in obj.items():
                if k == "run" or k in ID_NUMBERS or isinstance(v, (str, bool)):
                    continue
                if isinstance(v, list) and all(isinstance(x, (int, float)) for x in v):
                    # repeated tries inside one run (e.g. the 1 GB probe's first_screen_ms)
                    groups[key].setdefault(k, [[] for _ in files])[r].extend(map(float, v))
                elif isinstance(v, (int, float)):
                    runs = groups[key].setdefault(k, [[] for _ in files])
                    runs[r].append(float(v))
    out = []
    for key in order:
        name = ", ".join(f"{k}={v}" for k, v in key)
        out.append(f"\n**{name}**\n")
        out.append("| value | median of runs | worst | runs |")
        out.append("|---|---:|---:|---:|")
        for field, runs in groups[key].items():
            medians = [statistics.median(v) for v in runs if v]
            every = [x for v in runs for x in v]
            out.append(
                f"| {field} | {statistics.median(medians):.4g} | {max(every):.4g} | {len(medians)} |"
            )
    return out


def text(files):
    runs = [p.read_text().splitlines() for p in files]
    out = []
    for i, line in enumerate(runs[0]):
        if not line.lstrip().startswith("|"):
            out.append(line)
            continue
        same = [r[i] if i < len(r) else None for r in runs]
        if None in same or len({len(NUM.findall(s)) for s in same}) != 1:
            out.append(line + "  ⟵ runs differ here; run 1's line")
            continue
        tokens = [NUM.findall(s) for s in same]
        words_differ = len({NUM.sub("#", s) for s in same}) != 1
        parts = NUM.split(line)
        merged = [parts[0]]
        for j, tok in enumerate(tokens[0]):
            vals = [float(t[j]) for t in tokens]
            med, worst = statistics.median(vals), max(vals)
            cell = fmt(med, tok)
            if fmt(worst, tok) != cell:
                cell += f" [{fmt(worst, tok)}]"
            merged.append(cell)
            merged.append(parts[j + 1])
        if words_differ:
            merged.append("  ⟵ words differ between runs; run 1's words")
        out.append("".join(merged))
    return out


def main(root):
    runs = sorted(p for p in root.iterdir() if p.is_dir())
    if not runs:
        sys.exit(f"no run directories under {root}")
    print(f"# s4-measure: {len(runs)} runs ({', '.join(p.name for p in runs)})\n")
    print("Each number: median of the runs; [worst] = the largest, when it differs.\n")
    rels = sorted({f.relative_to(r) for r in runs for f in r.rglob("*") if f.is_file()})
    for rel in rels:
        files = [r / rel for r in runs if (r / rel).is_file()]
        print(f"\n## {rel} ({len(files)} of {len(runs)} runs)\n")
        if len(files) < len(runs):
            print(f"**Missing in {len(runs) - len(files)} runs.**\n")
        lines = jsonl(files) if rel.suffix == ".jsonl" else text(files)
        print("\n".join(lines))


def self_test():
    with tempfile.TemporaryDirectory() as d:
        root = Path(d)
        for r, (a, b, ms) in enumerate([(1.0, 10, 5.0), (3.0, 10, 9.0), (2.0, 10, 7.0)]):
            run = root / f"run{r + 1}"
            run.mkdir()
            (run / "t.md").write_text(f"head {r}\n| x | {a:.2f} / {b} |\n")
            (run / "j.jsonl").write_text(
                f'{{"probe":"p","mib":1,"run":1,"ms":{ms}}}\n{{"probe":"p","mib":1,"run":2,"ms":{ms + 1}}}\n'
            )
            (run / "l.jsonl").write_text(f'{{"label":"w","tries":[{ms}, 1, 2]}}\n')
        import io
        import contextlib

        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            main(root)
        got = buf.getvalue()
        assert "| x | 2.00 [3.00] / 10 |" in got, got
        assert "head 0" in got, got
        # run medians 5.5, 9.5, 7.5 -> 7.5; worst of all lines 10
        assert "| ms | 7.5 | 10 | 3 |" in got, got
        # lists: run medians 2, 2, 2 -> 2; worst 9
        assert "| tries | 2 | 9 | 3 |" in got, got
        # a table line that differs between runs is not merged
        (root / "run2" / "t.md").write_text("head\n| y | 1 / 2 |\n")
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            main(root)
        assert "words differ" in buf.getvalue(), buf.getvalue()
        (root / "run2" / "t.md").write_text("head\n| y | 1 |\n")
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            main(root)
        assert "runs differ" in buf.getvalue(), buf.getvalue()
    print("s4-median self-test: ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--self-test"]:
        self_test()
    elif len(sys.argv) == 2:
        main(Path(sys.argv[1]))
    else:
        sys.exit(__doc__)
