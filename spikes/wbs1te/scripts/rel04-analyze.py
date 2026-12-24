#!/usr/bin/env python3
"""Summarise one rel04-bench scenario folder as JSON (times in ms, sizes in bytes)."""
import json, os, sys

d, size, sha = sys.argv[1], int(sys.argv[2]), sys.argv[3]


def load(name):
    path = os.path.join(d, name)
    if not os.path.exists(path):
        return []
    out = []
    for line in open(path):
        line = line.strip()
        if line.startswith("{"):
            try:
                out.append(json.loads(line))
            except json.JSONDecodeError:
                pass  # a line cut by kill -9
    return out


def run_summary(events):
    prog = [e for e in events if e.get("event") == "progress"]
    if not events:
        return None
    s = {"events": len(events), "progress_events": len(prog)}
    if prog:
        ts = [p["t_ms"] for p in prog]
        gaps = [b - a for a, b in zip(ts, ts[1:])]
        first_byte = next((p["t_ms"] for p in prog if p["received"] > 0), None)
        s.update(
            first_progress_ms=ts[0],
            first_byte_ms=first_byte,
            max_gap_ms=max(gaps) if gaps else None,
            median_gap_ms=sorted(gaps)[len(gaps) // 2] if gaps else None,
            p99_gap_ms=sorted(gaps)[min(len(gaps) - 1, int(len(gaps) * 0.99))] if gaps else None,
            gaps_over_250ms=sum(1 for g in gaps if g > 250),
            last_done=prog[-1]["done"],
            received=prog[-1]["received"],
            retries=prog[-1]["retries"],
            last_phase=prog[-1]["phase"],
            duration_ms=ts[-1],
            peak_rate_bps=max(p["rate_bps"] for p in prog),
        )
        in_first_second = [p for p in prog if p["t_ms"] <= 1000]
        s["progress_events_in_first_second"] = len(in_first_second)
    for e in events:
        if e.get("event") == "start":
            s["resumed"] = e["resumed"]
        if e.get("event") == "failed":
            s["failed"] = e["code"]
    s["retry_reasons"] = [
        {"t_ms": e["t_ms"], "chunk": e["chunk"], "reason": e["reason"], "backoff_ms": e["backoff_ms"]}
        for e in events
        if e.get("event") == "retry"
    ]
    return s


out = {"scenario": os.path.basename(d), "size": size}
runs = [run_summary(load(n)) for n in ("run1.jsonl", "run2.jsonl")]
out["runs"] = [r for r in runs if r]
received = sum(r.get("received", 0) for r in out["runs"])
final = os.path.join(d, "final.sha256")
if os.path.exists(final):
    out["sha256_ok"] = open(final).read().strip() == sha
    out["lost_bytes"] = received - size
    out["lost_mib"] = round((received - size) / 1048576, 3)
stats = os.path.join(d, "netem-final.json")
if os.path.exists(stats):
    n = json.load(open(stats))
    out["proxy_down_bytes"] = n["down"]
    if os.path.exists(final):
        # Includes TLS and HTTP framing, so it is a little above the body bytes.
        out["proxy_overhead_and_lost_mib"] = round((n["down"] - size) / 1048576, 3)
out["netem"] = [e for e in load("netem.jsonl") if "start" in e.get("netem", "") or "end" in e.get("netem", "")]
for name in ("run1.jsonl.exit", "run2.jsonl.exit"):
    p = os.path.join(d, name)
    if os.path.exists(p):
        out[name] = open(p).read().strip()
print(json.dumps(out, indent=1))
