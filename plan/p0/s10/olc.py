#!/usr/bin/env python3
"""S10 sampler: runs one side's command and, once a second, reads the CPU time and memory of its
whole process tree (the command and everything it started).

usage: olc.py <side> <warm_s> <out.jsonl> -- <command...>

Prints one JSON line to <out.jsonl>: per-second CPU % of one core (mean over the window, p95 of
the seconds), RSS of the tree (peak and mean, MiB) and, once at the middle, the tree's physical
footprint (footprint(1): what macOS counts as the processes' memory, shared pages once). The
window starts warm_s + 1 s after the start and ends 2 s before the command ends (its teardown).
The command's own JSON line (frames shown, fps) is kept beside the numbers.
"""
import json, re, subprocess, sys, time


def tree_of(root):
    out = subprocess.run(["ps", "-A", "-o", "pid=,ppid=,time=,rss="],
                         capture_output=True, text=True).stdout
    rows = []
    for line in out.splitlines():
        p = line.split()
        if len(p) < 4:
            continue
        secs = 0.0
        for part in p[2].split(":"):
            secs = secs * 60 + float(part)
        rows.append((int(p[0]), int(p[1]), secs, int(p[3])))
    tree, grew = {root}, True
    while grew:
        grew = False
        for pid, ppid, _, _ in rows:
            if pid not in tree and ppid in tree:
                tree.add(pid)
                grew = True
    return {pid: (secs, rss) for pid, ppid, secs, rss in rows if pid in tree}


def footprint(pids):
    try:
        out = subprocess.run(["footprint", "--noCategories", "-f", "bytes", *map(str, pids)],
                             capture_output=True, text=True, timeout=30).stdout
    except Exception:
        return None
    total = re.search(r"Summary Footprint:\s*([0-9]+) B", out)
    if total:
        return int(total.group(1)) / 2**20
    m = re.findall(r"Footprint:\s*([0-9]+) B", out)
    return sum(int(x) for x in m) / 2**20 if m else None


def main():
    side, warm, out = sys.argv[1], float(sys.argv[2]), sys.argv[3]
    cmd = sys.argv[sys.argv.index("--") + 1:]
    t0 = time.monotonic()
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, text=True)
    samples, seen, foot, fp_raw = [], {}, None, None
    while proc.poll() is None:
        now = time.monotonic() - t0
        tree = tree_of(proc.pid)
        # CPU of a process that ended is kept at its last value, so the sum never goes back.
        for pid, (secs, _) in tree.items():
            seen[pid] = secs
        samples.append((now, sum(seen.values()), sum(r for _, r in tree.values()) / 1024))
        if foot is None and now > warm + 20:
            foot = footprint(list(tree))
        time.sleep(1.0 - ((time.monotonic() - t0) % 1.0))
    own = [l for l in proc.stdout.read().splitlines() if l.startswith("{")]
    win = [s for s in samples if s[0] >= warm + 1][:-2]
    pcts = sorted((b[1] - a[1]) / (b[0] - a[0]) * 100 for a, b in zip(win, win[1:]))
    p95 = pcts[min(len(pcts) - 1, int(round(0.95 * (len(pcts) - 1))))]
    res = {
        "side": side,
        "window_s": round(win[-1][0] - win[0][0], 1),
        "seconds": len(pcts),
        "cpu_mean_pct": round((win[-1][1] - win[0][1]) / (win[-1][0] - win[0][0]) * 100, 1),
        "cpu_p95_pct": round(p95, 1),
        "cpu_max_pct": round(pcts[-1], 1),
        "rss_peak_mib": round(max(s[2] for s in win), 1),
        "rss_mean_mib": round(sum(s[2] for s in win) / len(win), 1),
        "footprint_mib": round(foot, 1) if foot else None,
        "own": json.loads(own[-1]) if own else None,
    }
    with open(out, "a") as f:
        f.write(json.dumps(res) + "\n")
    print(json.dumps(res))


main()
