#!/usr/bin/env bash
# Remove everything the spike left in the repository: s8 draft releases, s8 tags, branch s8-feed.
#   cleanup.sh          list only
#   cleanup.sh --delete delete (drafts only: a published release is never touched)
# The secret S8_TEST_FEED_KEY is removed separately: gh secret delete S8_TEST_FEED_KEY -R <repo>
set -euo pipefail
: "${GH_REPO:?set GH_REPO}"
delete="${1:-}"
gh api --paginate "repos/$GH_REPO/releases?per_page=100" --jq '.[] | select(.draft and (.tag_name | test("^s8-(v|claimtest-|localtest-)"))) | "\(.id)\t\(.tag_name)"' |
while IFS=$'\t' read -r id tag; do
  echo "draft release $tag ($id)"
  [ "$delete" = --delete ] && gh api --method DELETE "repos/$GH_REPO/releases/$id"
done
gh api --paginate "repos/$GH_REPO/git/matching-refs/tags/s8-" --jq '.[].ref' |
while read -r ref; do
  echo "tag ${ref#refs/tags/}"
  [ "$delete" = --delete ] && gh api --method DELETE "repos/$GH_REPO/git/$ref"
done
if gh api "repos/$GH_REPO/git/ref/heads/s8-feed" >/dev/null 2>&1; then
  echo "branch s8-feed"
  [ "$delete" = --delete ] && gh api --method DELETE "repos/$GH_REPO/git/refs/heads/s8-feed"
fi
true
