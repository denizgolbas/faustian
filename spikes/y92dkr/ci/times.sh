#!/usr/bin/env bash
# Queue and run time of every job of the given workflow runs, as a Markdown table.
#   times.sh <run-id>...
# queue = started_at - created_at (waiting for a runner), run = completed_at - started_at.
set -euo pipefail
: "${GH_REPO:?set GH_REPO}"
echo "| run | job | runner | queue (s) | run (s) | result |"
echo "|---|---|---|---:|---:|---|"
for run in "$@"; do
  gh api --paginate "repos/$GH_REPO/actions/runs/$run/jobs?per_page=100" --jq '.jobs[] | [.name, (.labels | join(",")), .created_at, .started_at, (.completed_at // ""), (.conclusion // .status)] | @tsv' |
  python3 -c '
import sys, datetime
run = sys.argv[1]
def t(s): return datetime.datetime.strptime(s, "%Y-%m-%dT%H:%M:%SZ") if s else None
for line in sys.stdin:
    parts = line.rstrip("\n").split("\t")
    if len(parts) != 6: continue
    name, labels, created, started, completed, result = parts
    c, s, e = t(created), t(started), t(completed)
    queue = int((s - c).total_seconds()) if c and s else ""
    took = int((e - s).total_seconds()) if s and e else ""
    if result == "skipped": queue = took = ""
    if result == "queued":  # no runner yet: started_at is a placeholder
        queue = f">{int((datetime.datetime.utcnow() - c).total_seconds())}"; took = ""
    print(f"| {run} | {name} | {labels} | {queue} | {took} | {result} |")
' "$run"
done
