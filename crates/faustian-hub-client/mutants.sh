#!/usr/bin/env bash
# Mutation self-test for faustian-hub-client (item c98tv5): a check that cannot fail is worth
# nothing. Each mutant below plants one fault (in this crate, in the stand-in hub, or in the
# faustian-link code the resume and the chunk joining depend on); its test must go red for every
# one.
# The file is restored after each mutant, whatever happens.
#
# Usage: crates/faustian-hub-client/mutants.sh   (from the repository root; needs perl, cargo)
set -euo pipefail

cd "$(dirname "$0")/../.."
C=crates/faustian-hub-client
L=crates/faustian-link

# name @@ file @@ exact text @@ replacement @@ suite (each text must occur exactly once in its file).
# The suite is the test that must go red: hub = this crate's integration test, lib = its unit
# tests, chunks = the faustian-link chunk test; "-unix" / "-windows" = the planted code is built
# on that OS only, so the mutant is skipped on the other. "(R)" marks the reviewer's planted faults
# from the review of #177 (12 of their 14; "is_local defaults to true" is caught by faustian-link's
# own test, "ready trusted for a dead pid" is close to equivalent: the probe decides).
MUTANTS=(
  "failed start not noticed@@$C/src/start.rs@@&& !status.success()@@&& false@@hub"
  "(R) exit 0 fails the start@@$C/src/start.rs@@&& !status.success()@@&& true@@hub"
  "never spawns again after an exit 0@@$C/src/start.rs@@Some(_) => true,@@Some(_) => false,@@hub"
  "ready never required before the probe@@$C/src/start.rs@@j.state == HubState::Ready &&@@j.state != HubState::Ready &&@@hub"
  "(R) any probe error ends the start@@$C/src/start.rs@@Err(e) if e.may_retry() => {}@@Err(e) if false && e.may_retry() => {}@@hub"
  "start.lock ignored@@$C/src/start.rs@@if lock.is_some() && !hub_alive(&self.root) {@@if !hub_alive(&self.root) {@@hub"
  "a closed starter still spawns@@$C/src/start.rs@@if listed.closed {@@if false && listed.closed {@@hub"
  "(R) the hub's stderr thrown away@@$C/src/start.rs@@.stderr(Stdio::from(err));@@.stderr(Stdio::null()); drop(err);@@hub-unix"
  "(R) the hub inherits the caller's stdout@@$C/src/start.rs@@.stdout(Stdio::null())@@.stdout(Stdio::inherit())@@hub-unix"
  "(R) no setsid@@$C/src/start.rs@@if libc::setsid() == -1 {@@if false && libc::setsid() == -1 {@@hub-unix"
  "the hub inherits stray descriptors@@$C/src/start.rs@@if flags >= 0 && flags & libc::FD_CLOEXEC == 0 {@@if false && flags >= 0 {@@lib-unix"
  "the hub inherits stray handles@@$C/src/start.rs@@si.lpAttributeList = list;@@si.lpAttributeList = std::ptr::null_mut();@@lib-windows"
  "may_start ignored@@$C/src/client.rs@@starter: opts.may_start.then(|| opts.starter.clone()),@@starter: Some(opts.starter.clone()),@@hub"
  "v2 hub accepted@@$C/src/client.rs@@if protocol < opts.min_protocol {@@if false {@@hub"
  "(R) an older hub refused by the link not reported@@$C/src/client.rs@@if hub > 0 => ConnectError::V2HubRunning@@if hub > 1000 => ConnectError::V2HubRunning@@hub"
  "silent hub taken for no hub@@$C/src/client.rs@@Err(_) => Err(LinkError::Timeout(format!(@@Err(_) => Err(LinkError::NotRunning(format!(@@hub"
  "(R) a hung hub's pid never reported@@$C/src/client.rs@@.map(|j| j.pid),@@.and(None),@@hub"
  "(R) a hung hub is killed@@$C/src/client.rs@@.map(|j| j.pid),@@.inspect(|j| { let _ = if cfg!(windows) { std::process::Command::new(\"taskkill\").args([\"/F\", \"/PID\", &j.pid.to_string()]).status() } else { std::process::Command::new(\"kill\").args([\"-9\", &j.pid.to_string()]).status() }; }).map(|j| j.pid),@@hub"
  "a folder error not named@@$C/src/client.rs@@if let Some((path, why)) = folder_problem(&opts.root) {@@if let Some((path, why)) = None::<(PathBuf, String)> {@@hub"
  "reconnect never starts the hub@@$C/src/client.rs@@dial.armed.store(true, Ordering::Release);@@dial.armed.store(false, Ordering::Release);@@hub"
  "a clean stop counts as a crash@@$C/src/client.rs@@HubState::Starting | HubState::Ready | HubState::Draining)@@HubState::Starting | HubState::Ready | HubState::Draining | HubState::Stopping)@@hub"
  "a failed hub counts as a crash@@$C/src/client.rs@@HubState::Starting | HubState::Ready | HubState::Draining)@@HubState::Starting | HubState::Ready | HubState::Draining | HubState::Failed)@@hub"
  "(R) a crash while starting or draining not restarted@@$C/src/client.rs@@HubState::Starting | HubState::Ready | HubState::Draining)@@HubState::Ready)@@lib"
  "(R) a live hub counted as crashed@@$C/src/client.rs@@&& !same_process(j.pid, j.pid_start)@@&& true@@lib"
  "(R) a failed restart ends the link@@$C/src/client.rs@@Err(self.gone(format!(\"{why}; {e}\")))@@Err(LinkError::Unauthenticated(format!(\"{why}; {e}\")))@@hub"
  "restarts never capped@@$C/src/client.rs@@if self.failed_starts.load(Ordering::Relaxed) >= MAX_RESTARTS {@@if false {@@hub"
  "calls wait for their timeout when there is no hub@@$C/src/client.rs@@self.no_hub.send_replace(Some(why.clone()));@@drop(why.clone());@@hub"
  "hub replay skips one delta@@$C/src/bin/hubd_stub.rs@@.filter(|(k, _)| *k > n)@@.filter(|(k, _)| *k > n + 1)@@hub"
  "hub never replays (always reset)@@$C/src/bin/hubd_stub.rs@@Some((e, n)) if e == epoch &&@@Some((e, n)) if e != epoch &&@@hub"
  "(R) the stand-in accepts any cookie@@$C/src/bin/hubd_stub.rs@@let ok = matches!(&m, Msg::Auth(a)@@let ok = true || matches!(&m, Msg::Auth(a)@@hub"
  "link re-opens without since@@$L/src/client.rs@@(Resume::EpochSeq, Some(epoch), Some(seq)) => {@@(Resume::EpochSeq, Some(epoch), Some(seq)) if false => {@@hub"
  "custom dialler never local (no cookie)@@$L/src/transport/mod.rs@@Target::Custom(d) => d.is_local(),@@Target::Custom(d) => false && d.is_local(),@@hub"
  "chunks taken out of order@@$L/src/client.rs@@if n != c.next || of != c.of || n >= of {@@if of != c.of || n >= of {@@chunks"
  "result size never capped@@$L/src/client.rs@@if c.bytes.len() + bytes.len() > max {@@if false {@@chunks"
  "chunks for unknown calls kept@@$L/src/client.rs@@if !self.pending.contains_key(&id) {@@if false {@@chunks"
  "events ahead of their page lost@@$L/src/client.rs@@if waiting && self.orphans.len() < ORPHANS_MAX {@@if false && waiting {@@chunks"
  "binary chunk frames ignored@@$L/src/client.rs@@(Some(\"chunk\"), Some(id), Some(n), Some(of)) =>@@(Some(\"chunk\"), Some(id), Some(n), Some(of)) if false =>@@chunks"
)

backup=""
target=""
restore() { if [ -n "$backup" ]; then cp "$backup" "$target"; rm -f "$backup"; backup=""; fi; }
trap restore EXIT

killed=0
skipped=0
survived=()
for m in "${MUTANTS[@]}"; do
  name=${m%%@@*}; rest=${m#*@@}
  file=${rest%%@@*}; rest=${rest#*@@}
  from=${rest%%@@*}; rest=${rest#*@@}
  to=${rest%%@@*}; suite=${rest#*@@}
  case "${OSTYPE:-}" in
    msys* | cygwin* | win32*) os=windows ;;
    *) os=unix ;;
  esac
  only=${suite#*-}
  if [ "$only" != "$suite" ] && [ "$only" != "$os" ]; then
    echo "skipped:  $name ($only only)"
    skipped=$((skipped + 1))
    continue
  fi
  case ${suite%%-*} in
    hub) tests=(-p faustian-hub-client --features test-hub-stub --test hub) ;;
    lib) tests=(-p faustian-hub-client --features test-hub-stub --lib) ;;
    chunks) tests=(-p faustian-link --test chunks) ;;
    *) echo "::error::mutant '$name': unknown suite '$suite'"; exit 2 ;;
  esac
  target=$file
  backup=$(mktemp)
  cp "$file" "$backup"
  n=$(FROM="$from" perl -0ne '$c = () = /\Q$ENV{FROM}\E/g; print $c' "$file")
  if [ "$n" != 1 ]; then
    echo "::error::mutant '$name': the text occurs $n times in $file (must be once)"
    exit 2
  fi
  FROM="$from" TO="$to" perl -0pi -e 's/\Q$ENV{FROM}\E/$ENV{TO}/' "$file"
  log="${RUNNER_TEMP:-/tmp}/mutant.log"
  # A mutant that does not compile proves nothing: it must build, then fail its tests.
  if ! cargo test --locked -q "${tests[@]}" --no-run >"$log" 2>&1; then
    tail -20 "$log"
    echo "::error::mutant '$name' does not compile"
    exit 2
  fi
  if cargo test --locked -q "${tests[@]}" >"$log" 2>&1; then
    echo "SURVIVED: $name"
    survived+=("$name")
  else
    echo "killed:   $name"
    killed=$((killed + 1))
  fi
  restore
done
total=$((${#MUTANTS[@]} - skipped))
echo "mutants killed: $killed of $total"
if [ ${#survived[@]} -gt 0 ]; then
  printf '::error::mutant survived: %s\n' "${survived[@]}"
  exit 1
fi
