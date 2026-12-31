#!/usr/bin/env bash
# The user's systemd on a Linux runner (o29j8t): the hub takes a cgroup of its own from the
# user's service manager (crates/faustiand/src/tree.rs), as it does on a desktop, and
# crates/faustiand/tests/agent_tree.rs requires that way on CI. A runner has no login session,
# so no user manager: linger starts one, and its bus (dbus-user-session) is where
# XDG_RUNTIME_DIR says, beside the session bus of its own that dbus-run-session gives the tests.
set -euo pipefail
sudo apt-get install -yq --no-install-recommends dbus-user-session
user=$(id -un)
uid=$(id -u)
sudo loginctl enable-linger "$user"
# Returns once the user's manager has started, with its sockets (the bus among them).
sudo systemctl start "user@${uid}.service"
echo "XDG_RUNTIME_DIR=/run/user/${uid}" >> "$GITHUB_ENV"
if [ -S "/run/user/${uid}/bus" ]; then
  echo "user bus: /run/user/${uid}/bus"
else
  echo "::warning title=no user bus::/run/user/${uid}/bus is not there; the hub takes the chain way"
fi
