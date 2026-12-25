#!/usr/bin/env bash
# A shipped build must not contain the driver (plan/10 §2.4): the app built without the
# `automation` feature must not hold the driver's hello marker or its page script, and the
# automation build must hold both (so this check can fail).
#   usage: marker.sh <app built without features> <app built with automation>
set -euo pipefail
plain="$1"; auto="$2"; fail=0
for s in faustian-driver-v0 __faustianDriver drv.evalResult; do
  p=$(LC_ALL=C grep -a -c -F "$s" "$plain" || true)
  a=$(LC_ALL=C grep -a -c -F "$s" "$auto" || true)
  echo "$s: plain build $p, automation build $a"
  [ "$p" = 0 ] || { echo "FAIL: $s is in the build without automation"; fail=1; }
  [ "$a" != 0 ] || { echo "FAIL: $s is missing from the automation build"; fail=1; }
done
[ "$fail" = 0 ] && echo "marker check OK"
exit "$fail"
