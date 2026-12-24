#!/usr/bin/env bash
# Put one target live in the test feed: branch `s8-feed`, file feed/v1/test.json (+ .sig).
#   feed-publish.sh <s8-rel> <target> <version> <tag> <file>
# Targets publish on their own and at the same time, so the feed needs compare-and-swap. A git
# push gives that for free: a push that is not a fast-forward is refused, and we rebuild on the
# new head and try again. (A workflow `concurrency` group would not do: it keeps one waiting job
# and cancels the others.)
# The release key comes from the environment (S8_TEST_FEED_KEY); it is a throwaway test key.
set -euo pipefail
rel="$1"; target="$2"; version="$3"; tag="$4"; file="$5"
: "${GH_REPO:?set GH_REPO}" "${GH_TOKEN:?set GH_TOKEN}" "${S8_TEST_FEED_KEY:?set S8_TEST_FEED_KEY}"
here=$(cd "$(dirname "$0")/.." && pwd)
url="https://x-access-token:${GH_TOKEN}@github.com/${GH_REPO}.git"
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT

for attempt in 1 2 3 4 5 6 7 8 9 10; do
  rm -rf "$work/feed"
  if ! git clone -q --depth 1 --branch s8-feed "$url" "$work/feed" 2>/dev/null; then
    git init -q "$work/feed"
    git -C "$work/feed" checkout -q --orphan s8-feed
    git -C "$work/feed" remote add origin "$url"
  fi
  d="$work/feed/feed/v1"; mkdir -p "$d"
  cp "$here/keys/keys.json" "$here/keys/keys.json.sig" "$here/keys/root.pub" "$d/"
  "$rel" feed-add --feed "$d/test.json" --target "$target" --version "$version" --tag "$tag" --file "$file"
  "$rel" sign-feed --key-id rel-test --key env:S8_TEST_FEED_KEY "$d/test.json"
  # Never publish a feed our own clients would refuse.
  "$rel" verify --root-pub "$d/root.pub" --keys "$d/keys.json" --feed "$d/test.json" >/dev/null
  git -C "$work/feed" add -A
  git -C "$work/feed" -c user.name="s8-feed" -c user.email="s8-feed@users.noreply.github.com" commit -q -m "feed: $target $version ($tag)"
  if git -C "$work/feed" push -q origin HEAD:s8-feed 2>"$work/push.err"; then
    echo "live: $target $version (attempt $attempt)"
    exit 0
  fi
  echo "push refused (attempt $attempt), rebuilding on the new head" >&2
  sleep $(( RANDOM % 4 + 1 ))
done
sed "s#${GH_TOKEN}#***#g" "$work/push.err" >&2
exit 1
