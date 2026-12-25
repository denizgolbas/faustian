#!/usr/bin/env bash
# Writes v2's interface strings (Turkish table over the English one, as v2's chat page gets
# them) as JSON, from a checkout of v2. Nothing of v2 is copied into this repository.
#   prepare.sh <v2 checkout>/extension <out>/strings.json
set -euo pipefail
ext=$(cd "$1" && pwd); out="$2"
mkdir -p "$(dirname "$out")"
node -e '
const i18n = require(process.argv[1] + "/i18n.js");
i18n.setLanguage("tr");
process.stdout.write(JSON.stringify({ lang: i18n.language(), ...i18n.all() }));
' "$ext" >"$out"
echo "strings: $(wc -c <"$out") bytes"
