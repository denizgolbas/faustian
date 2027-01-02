#!/usr/bin/env bash
# Proves crates/kod_sum_tree/vendor/gpui_sum_tree is byte-for-byte the published
# gpui_sum_tree 0.3.0 from crates.io (Apache-2.0, unchanged; see crates/kod_sum_tree/NOTICE).
set -euo pipefail
cd "$(dirname "$0")/../.."

name=gpui_sum_tree
version=0.3.0
sha256=5cdf681a11f7069d6824434fc2a8e58fb24b3f65e69a1ffdc74142536e70d986  # crates.io index checksum
vendor=crates/kod_sum_tree/vendor/$name

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
curl -sSfL --retry 3 -o "$tmp/$name.crate" "https://static.crates.io/crates/$name/$name-$version.crate"

if command -v sha256sum >/dev/null; then got=$(sha256sum "$tmp/$name.crate" | cut -d' ' -f1)
else got=$(shasum -a 256 "$tmp/$name.crate" | cut -d' ' -f1); fi
if [ "$got" != "$sha256" ]; then
  echo "FAIL checksum: got $got, want $sha256"; exit 1
fi

tar -xzf "$tmp/$name.crate" -C "$tmp"
if diff -r "$tmp/$name-$version" "$vendor"; then
  echo "ok    $vendor == crates.io $name $version (sha256 $sha256)"
else
  echo "FAIL  $vendor differs from crates.io $name $version"; exit 1
fi
