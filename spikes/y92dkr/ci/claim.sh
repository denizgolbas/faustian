#!/usr/bin/env bash
# The Mac pools' claim (08-deep §3.4): the first leg to upload the asset `mac.claim` to the draft
# release wins; GitHub refuses a second asset of the same name (HTTP 422 already_exists).
#   claim.sh try <release-id> <pool>      prints won | lost; exit 0 for both, 1 on a real error
#   claim.sh done <release-id> <pool> <file>...   upload mac.done (run id and sha256 list)
#   claim.sh recover <release-id> <max-age-seconds>
#                                         prints done | none | fresh | recovered
# The winner is decided by reading the claim back, not by the upload's exit code: a lost response
# or a retry must not turn the winner into a loser. The claim is kept after mac.done: deleting it
# would let a late leg claim again.
# Needs GH_TOKEN and GH_REPO.
set -euo pipefail
: "${GH_REPO:?set GH_REPO}"
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT

asset() {  # name -> "id<TAB>state<TAB>created_at", empty when missing
  gh api "repos/$GH_REPO/releases/$1/assets?per_page=100" --jq ".[] | select(.name == \"$2\") | [.id, .state, .created_at] | @tsv"
}
epoch() { python3 -c 'import sys,datetime;print(int(datetime.datetime.strptime(sys.argv[1],"%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=datetime.timezone.utc).timestamp()))' "$1"; }

cmd="$1"; shift
# The claim lives only in drafts: never write to a published (product) release.
[ "$(gh api "repos/$GH_REPO/releases/$1" --jq .draft)" = true ] || { echo "release $1 is not a draft" >&2; exit 1; }
case "$cmd" in
  try)
    rel="$1"; pool="$2"
    me="${GITHUB_RUN_ID:-local}/${GITHUB_RUN_ATTEMPT:-1}/$pool/$$-$RANDOM"
    if [ -n "$(asset "$rel" mac.done)" ]; then echo lost; exit 0; fi
    printf '{"owner":"%s","pool":"%s","at":"%s"}\n' "$me" "$pool" "$(date -u +%Y-%m-%dT%H:%M:%SZ)" >"$tmp/mac.claim"
    for attempt in 1 2 3; do
      if gh api --method POST -H "Content-Type: application/octet-stream" \
          "https://uploads.github.com/repos/$GH_REPO/releases/$rel/assets?name=mac.claim" --input "$tmp/mac.claim" >"$tmp/out" 2>"$tmp/err"; then
        echo won; exit 0
      fi
      echo "claim attempt $attempt: $(tr '\n' ' ' <"$tmp/err" | cut -c1-200)" >&2
      # Whose claim is there now?
      a=$(asset "$rel" mac.claim)
      if [ -n "$a" ]; then
        id=${a%%$'\t'*}
        if gh api -H "Accept: application/octet-stream" "repos/$GH_REPO/releases/assets/$id" >"$tmp/theirs" 2>/dev/null \
            && grep -q "\"owner\":\"$me\"" "$tmp/theirs"; then
          echo won; exit 0
        fi
        echo lost; exit 0
      fi
      sleep $(( attempt * 5 ))
    done
    echo "could not claim and nobody else holds the claim" >&2
    exit 1 ;;
  done)
    rel="$1"; pool="$2"; shift 2
    {
      printf '{"pool":"%s","run":"%s","at":"%s","files":{' "$pool" "${GITHUB_RUN_ID:-local}" "$(date -u +%Y-%m-%dT%H:%M:%SZ)"
      sep=""
      for f in "$@"; do
        printf '%s"%s":"%s"' "$sep" "$(basename "$f")" "$(shasum -a 256 "$f" | cut -d' ' -f1)"; sep=","
      done
      printf '}}\n'
    } >"$tmp/mac.done"
    gh api --method POST -H "Content-Type: application/octet-stream" \
      "https://uploads.github.com/repos/$GH_REPO/releases/$rel/assets?name=mac.done" --input "$tmp/mac.done" --jq '"uploaded \(.name)"' ;;
  recover)
    rel="$1"; max="$2"
    if [ -n "$(asset "$rel" mac.done)" ]; then echo done; exit 0; fi
    a=$(asset "$rel" mac.claim)
    if [ -z "$a" ]; then echo none; exit 0; fi
    IFS=$'\t' read -r id state created <<<"$a"
    age=$(( $(date +%s) - $(epoch "$created") ))
    echo "mac.claim: state=$state age=${age}s limit=${max}s" >&2
    if [ "$age" -le "$max" ]; then echo fresh; exit 0; fi
    gh api --method DELETE "repos/$GH_REPO/releases/assets/$id"
    echo recovered ;;
  *) echo "unknown command $cmd" >&2; exit 2 ;;
esac
