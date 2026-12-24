#!/usr/bin/env bash
# Put one target live in the test feed: branch `s8-feed`, file feed/v1/test.json (+ .sig).
#   feed-publish.sh <target> <version> <tag> <file>
#
# This runs in the one job that holds the write token and the feed key, so it uses only what
# the runner image ships (python3 standard library, openssl 3, git): no binary built from
# third-party crates is executed here. A read-only job checks the result with s8-rel afterwards,
# which also proves that two independent implementations agree on the format.
#
# Targets publish on their own and at the same time, so the feed needs compare-and-swap. A git
# push gives that for free: a push that is not a fast-forward is refused, and we rebuild on the
# new head and try again. (A workflow `concurrency` group would not do: it keeps one waiting job
# and cancels the others.)
# The release key comes from the environment (S8_TEST_FEED_KEY); it is a throwaway test key.
set -euo pipefail
target="$1"; version="$2"; tag="$3"; file="$4"
: "${GH_REPO:?set GH_REPO}" "${GH_TOKEN:?set GH_TOKEN}" "${S8_TEST_FEED_KEY:?set S8_TEST_FEED_KEY}"
here=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
# The token goes to git through a header, not into the URL or the clone's config.
auth="AUTHORIZATION: basic $(printf 'x-access-token:%s' "$GH_TOKEN" | base64 | tr -d '\n')"
g() { git -c "http.https://github.com/.extraheader=$auth" "$@"; }
url="https://github.com/${GH_REPO}.git"

# Ed25519 keys as PEM for openssl: the fixed DER prefix plus the 32 raw bytes.
(umask 077; python3 - "$here/keys/keys.json" "$work" <<'PY'
import base64, json, os, sys
keys, work = sys.argv[1:]
pem = lambda kind, der: f"-----BEGIN {kind} KEY-----\n{base64.encodebytes(der).decode()}-----END {kind} KEY-----\n"
seed = base64.b64decode(os.environ["S8_TEST_FEED_KEY"].strip())
assert len(seed) == 32, "the feed key is 32 bytes"
open(os.path.join(work, "rel.pem"), "w").write(pem("PRIVATE", bytes.fromhex("302e020100300506032b657004220420") + seed))
pub = next(k["pub"] for k in json.load(open(keys))["keys"] if k["id"] == "rel-test")
open(os.path.join(work, "rel.pub.pem"), "w").write(pem("PUBLIC", bytes.fromhex("302a300506032b6570032100") + base64.b64decode(pub)))
PY
)

for attempt in 1 2 3 4 5 6 7 8 9 10; do
  rm -rf "$work/feed"
  if ! g clone -q --depth 1 --branch s8-feed "$url" "$work/feed" 2>/dev/null; then
    git init -q "$work/feed"
    git -C "$work/feed" checkout -q --orphan s8-feed
    git -C "$work/feed" remote add origin "$url"
  fi
  d="$work/feed/feed/v1"; mkdir -p "$d"
  cp "$here/keys/keys.json" "$here/keys/keys.json.sig" "$here/keys/root.pub" "$d/"
  python3 - "$d/test.json" "$target" "$version" "$tag" "$file" <<'PY'
import hashlib, json, os, sys, time
path, target, version, tag, file = sys.argv[1:]
try:
    feed = json.load(open(path))
except FileNotFoundError:
    feed = {"v": 1, "channel": "test", "targets": {}}
data = open(file, "rb").read()
feed["targets"][target] = {"version": version, "file": os.path.basename(file), "sha256": hashlib.sha256(data).hexdigest(),
                           "size": len(data), "tag": tag, "published": int(time.time())}
json.dump(feed, open(path, "w"), indent=2, sort_keys=True)
open(path, "a").write("\n")
PY
  openssl pkeyutl -sign -inkey "$work/rel.pem" -rawin -in "$d/test.json" -out "$work/sig.bin"
  # Never publish a feed whose signature the listed release key does not verify.
  openssl pkeyutl -verify -pubin -inkey "$work/rel.pub.pem" -rawin -in "$d/test.json" -sigfile "$work/sig.bin" >/dev/null
  printf '{"key":"rel-test","sig":"%s"}' "$(base64 <"$work/sig.bin" | tr -d '\n')" >"$d/test.json.sig"
  git -C "$work/feed" add -A
  git -C "$work/feed" -c user.name="s8-feed" -c user.email="s8-feed@users.noreply.github.com" commit -q -m "feed: $target $version ($tag)"
  # Only ever this one branch.
  if g -C "$work/feed" push -q origin HEAD:refs/heads/s8-feed 2>"$work/push.err"; then
    echo "live: $target $version (attempt $attempt)"
    exit 0
  fi
  echo "push refused (attempt $attempt), rebuilding on the new head" >&2
  sleep $(( RANDOM % 4 + 1 ))
done
cat "$work/push.err" >&2
exit 1
