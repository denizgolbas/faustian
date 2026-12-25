#!/usr/bin/env bash
# A shipped build must not contain the driver (plan/10 §2.4): the app built without the
# `automation` feature must not hold the driver's flag, hello marker, token files, page script,
# commands, wait engine or connection, and the automation build must hold each (so this check
# can fail). The strings stand for: the flag and its home (--automation, driver-token,
# .faustian-scratch, runner-token, FAUSTIAN_DRIVER_AUTH), the hello (faustian-driver-v0), the
# page script and its commands (__faustianDriver, drv.*, island.eval, MutationObserver), the
# connection (driver-read thread, TcpStream), the wait engine and island deadlines (its error
# codes island_timeout, rate_limited).
#   usage: marker.sh <app built without features> <app built with automation>
set -euo pipefail
plain="$1"; auto="$2"; fail=0
for s in --automation driver-token .faustian-scratch runner-token FAUSTIAN_DRIVER_AUTH \
  faustian-driver-v0 __faustianDriver drv.evalResult drv.query drv.click drv.type drv.wait \
  drv.attached island.eval MutationObserver driver-read TcpStream island_timeout rate_limited; do
  p=$(LC_ALL=C grep -a -c -F -e "$s" "$plain" || true)
  a=$(LC_ALL=C grep -a -c -F -e "$s" "$auto" || true)
  echo "$s: plain build $p, automation build $a"
  [ "$p" = 0 ] || { echo "FAIL: $s is in the build without automation"; fail=1; }
  [ "$a" != 0 ] || { echo "FAIL: $s is missing from the automation build"; fail=1; }
done
[ "$fail" = 0 ] && echo "marker check OK"
exit "$fail"
