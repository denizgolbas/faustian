#!/usr/bin/env bash
# Updater swap test: an installed s8-rel verifies a signed feed and replaces ITSELF, while running,
# with the next version. Then a tampered feed must be refused and leave the file alone.
#   swap.sh <s8-rel> <s8-rel of the next version> <next version> <target>
# The keys are made here and thrown away with the temp folder.
set -euo pipefail
cur="$1"; next="$2"; nextver="$3"; target="$4"
ext=""; case "$cur" in *.exe) ext=".exe" ;; esac
w=$(mktemp -d); trap 'rm -rf "$w"' EXIT
mkdir -p "$w/installed" "$w/dl" "$w/trust"
cp "$cur" "$w/installed/s8-rel$ext"; cp "$next" "$w/dl/s8-rel-next$ext"
app="$w/installed/s8-rel$ext"; chmod +x "$app"

"$app" keygen "$w/trust/root" >/dev/null
relpub=$("$app" keygen "$w/trust/rel")
printf '{"v":1,"keys":[{"id":"rel-test","pub":"%s","notAfter":"2099-12-31"}],"revoked":[]}\n' "$relpub" >"$w/trust/keys.json"
"$app" sign-keys --root-key "$w/trust/root.key" "$w/trust/keys.json"
"$app" feed-add --feed "$w/trust/feed.json" --target "$target" --version "$nextver" --file "$w/dl/s8-rel-next$ext"
"$app" sign-feed --key-id rel-test --key "$w/trust/rel.key" "$w/trust/feed.json"
args=(--root-pub "$w/trust/root.pub" --keys "$w/trust/keys.json" --feed "$w/trust/feed.json" --target "$target" --dir "$w/dl")

before=$("$app" --version)
[ "$before" != "s8-rel $nextver" ] || { echo "FAIL the two builds have the same version"; exit 1; }

# 1. A tampered feed is refused and nothing changes.
cp "$w/trust/feed.json" "$w/trust/feed.good"
sed 's/"size": *[0-9]*/"size": 1/' "$w/trust/feed.good" >"$w/trust/feed.json"
if "$app" apply "${args[@]}" 2>"$w/err"; then echo "FAIL a tampered feed was accepted"; exit 1; fi
grep -q "bad signature on feed.json" "$w/err" || { echo "FAIL wrong error: $(cat "$w/err")"; exit 1; }
[ "$("$app" --version)" = "$before" ] || { echo "FAIL the file changed after a refused update"; exit 1; }
cp "$w/trust/feed.good" "$w/trust/feed.json"

# 2. A good feed but a corrupted download is refused.
cp "$w/dl/s8-rel-next$ext" "$w/dl/keep"; printf 'x' >>"$w/dl/s8-rel-next$ext"
if "$app" apply "${args[@]}" 2>"$w/err"; then echo "FAIL a corrupted download was accepted"; exit 1; fi
grep -q "mismatch" "$w/err" || { echo "FAIL wrong error: $(cat "$w/err")"; exit 1; }
cp "$w/dl/keep" "$w/dl/s8-rel-next$ext"

# 3. The real update: the running program swaps its own file.
"$app" apply "${args[@]}"
after=$("$app" --version)
[ "$after" = "s8-rel $nextver" ] || { echo "FAIL after the swap --version says '$after'"; exit 1; }
[ ! -e "$app.old" ] || { echo "FAIL $app.old was not cleaned up on the next start"; exit 1; }
[ ! -e "$app.new" ] || { echo "FAIL $app.new was left"; exit 1; }
echo "PASS swap $target: '$before' -> '$after' (tampered feed and corrupted download refused)"
