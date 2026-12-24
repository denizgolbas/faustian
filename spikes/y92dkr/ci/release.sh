#!/usr/bin/env bash
# Draft-release helpers. Everything goes through release ids: the "get release by tag" API does
# not return drafts, and two drafts may share one tag name, so only the `plan` job creates one.
#   release.sh ensure <tag>            print the id of the draft for <tag>; create it if missing
#   release.sh wait <tag> [seconds]    print the id once the draft exists (never creates)
#   release.sh upload <id> <file>...   upload assets; an existing name is an error
#   release.sh assets <id>             name<TAB>id<TAB>state<TAB>created_at per asset
# Needs GH_TOKEN and GH_REPO (owner/name).
set -euo pipefail
: "${GH_REPO:?set GH_REPO}"

find_id() {
  gh api "repos/$GH_REPO/releases?per_page=100" --jq ".[] | select(.tag_name == \"$1\") | .id" | head -n 1
}

cmd="$1"; shift
case "$cmd" in
  ensure)
    id=$(find_id "$1")
    if [ -z "$id" ]; then
      id=$(gh api --method POST "repos/$GH_REPO/releases" -f tag_name="$1" -f name="$1" -F draft=true -F prerelease=true \
        -f body="S8 spike test release (y92dkr). Throwaway; safe to delete." --jq .id)
    fi
    echo "$id" ;;
  wait)
    deadline=$(( $(date +%s) + ${2:-600} ))
    while :; do
      id=$(find_id "$1")
      [ -n "$id" ] && { echo "$id"; exit 0; }
      [ "$(date +%s)" -ge "$deadline" ] && { echo "no draft release for $1" >&2; exit 1; }
      sleep 10
    done ;;
  upload)
    id="$1"; shift
    # Spike assets may only ever land in a draft: a published release is the product's.
    [ "$(gh api "repos/$GH_REPO/releases/$id" --jq .draft)" = true ] || { echo "release $id is not a draft: refusing to upload" >&2; exit 1; }
    for f in "$@"; do
      name=$(basename "$f")
      gh api --method POST -H "Content-Type: application/octet-stream" \
        "https://uploads.github.com/repos/$GH_REPO/releases/$id/assets?name=$name" --input "$f" --jq '"uploaded \(.name) \(.size)"'
    done ;;
  assets)
    gh api "repos/$GH_REPO/releases/$1/assets?per_page=100" --jq '.[] | [.name, .id, .state, .created_at] | @tsv' ;;
  *) echo "unknown command $cmd" >&2; exit 2 ;;
esac
