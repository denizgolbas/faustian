#!/usr/bin/env bash
# Mutation self-test for faustian-hub-client (item c98tv5): a check that cannot fail is worth
# nothing. Each mutant below plants one fault (in this crate, in the stand-in hub, or in the
# faustian-link code the resume depends on); the integration test must go red for every one.
# The file is restored after each mutant, whatever happens.
#
# Usage: crates/faustian-hub-client/mutants.sh   (from the repository root; needs perl, cargo)
set -euo pipefail

cd "$(dirname "$0")/../.."
C=crates/faustian-hub-client
L=crates/faustian-link

# name @@ file @@ exact text @@ replacement (each text must occur exactly once in its file)
MUTANTS=(
  "failed start not noticed@@$C/src/start.rs@@&& !status.success()@@&& false"
  "ready never required before the probe@@$C/src/start.rs@@j.state == HubState::Ready &&@@j.state != HubState::Ready &&"
  "may_start ignored@@$C/src/client.rs@@starter: opts.may_start.then(|| opts.starter.clone()),@@starter: Some(opts.starter.clone()),"
  "v2 hub accepted@@$C/src/client.rs@@if protocol < opts.min_protocol {@@if false {"
  "silent hub taken for no hub@@$C/src/client.rs@@Err(_) => Err(LinkError::Timeout(format!(@@Err(_) => Err(LinkError::NotRunning(format!("
  "reconnect never starts the hub@@$C/src/client.rs@@dial.armed.store(true, Ordering::Release);@@dial.armed.store(false, Ordering::Release);"
  "a clean stop counts as a crash@@$C/src/client.rs@@HubState::Starting | HubState::Ready | HubState::Draining)@@HubState::Starting | HubState::Ready | HubState::Draining | HubState::Stopping)"
  "hub replay skips one delta@@$C/src/bin/hubd_stub.rs@@.filter(|(k, _)| *k > n)@@.filter(|(k, _)| *k > n + 1)"
  "hub never replays (always reset)@@$C/src/bin/hubd_stub.rs@@Some((e, n)) if e == epoch &&@@Some((e, n)) if e != epoch &&"
  "link re-opens without since@@$L/src/client.rs@@(Resume::EpochSeq, Some(epoch), Some(seq)) => {@@(Resume::EpochSeq, Some(epoch), Some(seq)) if false => {"
  "custom dialler never local (no cookie)@@$L/src/transport/mod.rs@@Target::Custom(d) => d.is_local(),@@Target::Custom(d) => false && d.is_local(),"
)

backup=""
target=""
restore() { if [ -n "$backup" ]; then cp "$backup" "$target"; rm -f "$backup"; backup=""; fi; }
trap restore EXIT

killed=0
survived=()
for m in "${MUTANTS[@]}"; do
  name=${m%%@@*}; rest=${m#*@@}
  file=${rest%%@@*}; rest=${rest#*@@}
  from=${rest%%@@*}; to=${rest#*@@}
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
  if ! cargo test --locked -q -p faustian-hub-client --features test-hub-stub --test hub --no-run >"$log" 2>&1; then
    tail -20 "$log"
    echo "::error::mutant '$name' does not compile"
    exit 2
  fi
  if cargo test --locked -q -p faustian-hub-client --features test-hub-stub --test hub >"$log" 2>&1; then
    echo "SURVIVED: $name"
    survived+=("$name")
  else
    echo "killed:   $name"
    killed=$((killed + 1))
  fi
  restore
done
total=${#MUTANTS[@]}
echo "mutants killed: $killed of $total"
if [ ${#survived[@]} -gt 0 ]; then
  printf '::error::mutant survived: %s\n' "${survived[@]}"
  exit 1
fi
