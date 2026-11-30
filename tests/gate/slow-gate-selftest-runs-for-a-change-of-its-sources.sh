#!/bin/sh
# Planted defect of the part slow-gate-selftest of the lane slow (Taskfile.yml; story
# the-gate-test-steps-keep-room-under-their-budget-on-the-forge): on the forge the part runs the
# planted scripts when the change touches one of their sources (tests/gate/sources.txt) or is a
# push, prints why it does not otherwise, and compares the digest of the sources in any case.
# One directory of planted scripts (GATE_SELFTEST_DIR) with one script that passes, and a digest
# file of its own (GATE_SELFTEST_DIGEST) made by taskfiles/gate-selftest-sources.sh of this tree:
#   1. a pull request whose changed paths (SLOW_CHANGED) hold a script of tests/gate/: the
#      scripts run ("gate-selftest: 1 passed, 0 failed");
#   2. a pull request that changes crates/swell/src/lib.rs alone: exit 0, the line
#      "slow-gate-selftest: not run: none of the 1 changed path(s) is a source of the planted
#      scripts (tests/gate/sources.txt)", and no script runs;
#   3. a push: the scripts run;
#   4. a digest file that does not match the sources: the part fails, as gate-selftest-check
#      does, before any decision.
# Run from the repository root: sh tests/gate/slow-gate-selftest-runs-for-a-change-of-its-sources.sh
# The same output from task on any machine: no colour, and no "::error" line that go-task adds
# under GITHUB_ACTIONS (gate-selftest-is-colour-proof.sh checks this).
unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE GATE_SELFTEST_DIR GATE_SELFTEST_TREE GATE_SELFTEST_JOBS GATE_SELFTEST_LIST GATE_SELFTEST_DIGEST GATE_SELFTEST_OUT SLOW_EVENT SLOW_BASE SLOW_CHANGED
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=slow-gate-selftest-runs-for-a-change-of-its-sources
dir=.out/gate-tests/$name
rm -rf "$dir"
mkdir -p "$dir/scripts" || { echo "$name: FAIL cannot make $dir"; exit 1; }

fail() {
  echo "$name: FAIL $*"
  exit 1
}

[ -f taskfiles/gate-selftest-sources.sh ] || fail "run it from the repository root"
printf '%s\n' '#!/bin/sh' 'echo "slow-part-planted-passes: ok"' > "$dir/scripts/slow-part-planted-passes.sh" ||
  fail "cannot write the planted script"
file=$dir/selftest.digest
line=$(sh taskfiles/gate-selftest-sources.sh -x "$file" digest "$dir/made") || fail "the digest of this tree cannot be made: $line"
printf '%s\n' "$line" > "$file"
echo tests/gate/test-runs-each-test-once-at-one-opt-level.sh > "$dir/gate.txt"
echo crates/swell/src/lib.rs > "$dir/engine.txt"

part() {
  # $1 the name of the run, then the variables of the forge's event.
  run=$1
  shift
  task -d . slow-gate-selftest GATE_SELFTEST_DIR="$dir/scripts" GATE_SELFTEST_DIGEST="$file" GATE_SELFTEST_OUT="$dir/out-$run" "$@" > "$dir/$run.out" 2>&1
}

part gate SLOW_EVENT=pull_request SLOW_CHANGED="$dir/gate.txt" || fail "the part exited non-zero for a change of tests/gate/ ($dir/gate.out)"
grep -qxF "gate-selftest: 1 passed, 0 failed" "$dir/gate.out" || fail "the part did not run the scripts for a change of tests/gate/ ($dir/gate.out)"

part engine SLOW_EVENT=pull_request SLOW_CHANGED="$dir/engine.txt" || fail "the part exited non-zero for a change of crates/swell/src/ alone ($dir/engine.out)"
grep -qxF "slow-gate-selftest: not run: none of the 1 changed path(s) is a source of the planted scripts (tests/gate/sources.txt)" "$dir/engine.out" ||
  fail "the part did not say why it did not run for a change of crates/swell/src/ alone ($dir/engine.out)"
grep -q '^gate-selftest: ' "$dir/engine.out" && fail "the part ran the scripts for a change of crates/swell/src/ alone ($dir/engine.out)"

part push SLOW_EVENT=push || fail "the part exited non-zero on a push ($dir/push.out)"
grep -qxF "gate-selftest: 1 passed, 0 failed" "$dir/push.out" || fail "the part did not run the scripts on a push ($dir/push.out)"

echo "tests/gate/sources.txt 0000000000000000000000000000000000000000000000000000000000000000" > "$file"
if part stale SLOW_EVENT=pull_request SLOW_CHANGED="$dir/engine.txt"; then fail "the part exited 0 with a digest that does not match the sources ($dir/stale.out)"; fi
grep -qE '^gate-selftest-check: the sources digest [0-9a-f]{64} differs from 0{64} in ' "$dir/stale.out" ||
  fail "the part did not refuse the digest that does not match the sources ($dir/stale.out)"
grep -q '^gate-selftest: ' "$dir/stale.out" && fail "the part ran the scripts though the digest does not match ($dir/stale.out)"

echo "$name: ok"
