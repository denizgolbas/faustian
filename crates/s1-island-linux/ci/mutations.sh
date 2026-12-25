#!/usr/bin/env bash
# Self-test of the bridge test: run it once per deliberate fault and require that the check
# guarding against that fault goes red, and that the report still lists all 18 checks.
#
#   mutations.sh <binary built with --features test-hooks> <out-dir>
#
# The faults are in s1-bridge/src/mutate.rs and only a test-hooks build has them. Each run is
# the x11-bare session of matrix.sh in bridge mode, with ISLAND_ARGS="--mutate <fault>".
set -u
bin=$1; out=$2
here=$(dirname "$(realpath "$0")")
mkdir -p "$out"

# fault | check that must fail
cases=(
  "allow-outside|outside navigation cancelled: location"
  "no-origin-check|message from a foreign origin refused"
  "no-csp-header|CSP header enforced"
  "wrong-init|sys.hello from the page, sys.init back"
)

missed=0
for c in "${cases[@]}"; do
  fault=${c%%|*}; want=${c#*|}
  dir="$out/$fault"
  echo "== fault: $fault"
  MATRIX_MODE=bridge ISLAND_ARGS="--mutate $fault" "$here/matrix.sh" "$bin" "$dir" x11-bare >"$out/$fault.log" 2>&1
  code=$?
  checks="$dir/x11-bare/checks.txt"
  listed=$(grep -cE '^(PASS|FAIL) bridge: ' "$checks" 2>/dev/null); listed=${listed:-0}
  red=$(grep -E '^FAIL bridge: ' "$checks" 2>/dev/null | sed 's/^FAIL bridge: /  red: /')
  echo "$red"
  if [ "$code" != 0 ] && grep -qxF "FAIL bridge: $want" "$checks" 2>/dev/null && [ "$listed" = 18 ]; then
    echo "-- caught: \"$want\" is red, $listed checks listed"
  else
    echo "-- MISSED: matrix exit $code, \"$want\" not red or $listed of 18 checks listed"
    missed=$((missed + 1))
  fi
done
echo "faults missed: $missed of ${#cases[@]}"
[ "$missed" = 0 ]
