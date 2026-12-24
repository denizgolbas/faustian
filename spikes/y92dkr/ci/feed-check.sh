#!/usr/bin/env bash
# Read-only check of the published test feed with the client-side verifier (s8-rel).
#   feed-check.sh <s8-rel> <tag>
# Fetches feed/v1/* from branch s8-feed, walks the whole chain from the root public key in THIS
# checkout (not the one on the branch), and lists the targets that are live for <tag>.
set -euo pipefail
rel="$1"; tag="$2"
: "${GH_REPO:?set GH_REPO}"
here=$(cd "$(dirname "$0")/.." && pwd)
w=$(mktemp -d); trap 'rm -rf "$w"' EXIT
for f in test.json test.json.sig keys.json keys.json.sig; do
  gh api -H "Accept: application/vnd.github.raw" "repos/$GH_REPO/contents/feed/v1/$f?ref=s8-feed" >"$w/$f"
done
"$rel" verify --root-pub "$here/keys/root.pub" --keys "$w/keys.json" --feed "$w/test.json" >"$w/ok"
echo "feed signature chain: ok ($(wc -l <"$w/ok" | tr -d ' ') targets)"
python3 - "$w/test.json" "$tag" <<'PY'
import json, sys
feed, tag = json.load(open(sys.argv[1])), sys.argv[2]
live = sorted(t for t, e in feed["targets"].items() if e.get("tag") == tag)
print(f"live for {tag}: {len(live)}/6: {' '.join(live) or 'none'}")
PY
