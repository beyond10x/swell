#!/bin/sh
# Planted defect of the task gate-selftest-digest (Taskfile.yml; story
# the-gate-test-steps-keep-room-under-their-budget-on-the-forge): the one task that writes the
# digest of the sources of the planted scripts writes it only after gate-selftest passed, so a
# digest file never vouches for scripts that failed.
# Two directories of planted scripts (GATE_SELFTEST_DIR), each with one script, and a digest
# file of its own (GATE_SELFTEST_DIGEST) that holds "planted old digest" before each run:
#   1. a script that exits 1: gate-selftest-digest exits non-zero, says the file is left as it
#      was, and the file still holds the old line;
#   2. a script that passes: it exits 0 and the file holds "tests/gate/sources.txt <sha256>",
#      the digest taskfiles/gate-selftest-sources.sh makes of this tree.
# Run from the repository root: sh tests/gate/gate-selftest-digest-writes-nothing-when-a-script-fails.sh
# The same output from task on any machine: no colour, and no "::error" line that go-task adds
# under GITHUB_ACTIONS (gate-selftest-is-colour-proof.sh checks this).
unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE GATE_SELFTEST_DIR GATE_SELFTEST_TREE GATE_SELFTEST_JOBS GATE_SELFTEST_LIST GATE_SELFTEST_DIGEST GATE_SELFTEST_OUT
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=gate-selftest-digest-writes-nothing-when-a-script-fails
dir=.out/gate-tests/$name
rm -rf "$dir"
mkdir -p "$dir/failing" "$dir/passing" || { echo "$name: FAIL cannot make $dir"; exit 1; }

fail() {
  echo "$name: FAIL $*"
  exit 1
}

[ -f taskfiles/gate-selftest-sources.sh ] || fail "run it from the repository root"
printf '%s\n' '#!/bin/sh' 'echo "digest-planted-fails: FAIL planted"' 'exit 1' > "$dir/failing/digest-planted-fails.sh" ||
  fail "cannot write the failing script"
printf '%s\n' '#!/bin/sh' 'echo "digest-planted-passes: ok"' > "$dir/passing/digest-planted-passes.sh" ||
  fail "cannot write the passing script"

file=$dir/selftest.digest
run() {
  # $1 the directory of planted scripts.
  echo "planted old digest" > "$file" || fail "cannot write $file"
  task -d . gate-selftest-digest GATE_SELFTEST_DIR="$dir/$1" GATE_SELFTEST_DIGEST="$file" GATE_SELFTEST_OUT="$dir/out-$1" > "$dir/$1.out" 2>&1
}

if run failing; then fail "gate-selftest-digest exited 0 though its script failed ($dir/failing.out)"; fi
grep -qxF "planted old digest" "$file" || fail "gate-selftest-digest wrote $file though its script failed ($dir/failing.out)"
grep -qE "^gate-selftest-digest: gate-selftest exited [1-9][0-9]*; $file is left as it was$" "$dir/failing.out" ||
  fail "gate-selftest-digest did not say that gate-selftest failed and $file is left as it was ($dir/failing.out)"

run passing || fail "gate-selftest-digest exited non-zero though its script passed ($dir/passing.out)"
line=$(sh taskfiles/gate-selftest-sources.sh -x "$file" digest "$dir/made") || fail "the digest of this tree cannot be made: $line"
grep -qxF "$line" "$file" && [ "$(awk 'END { print NR }' "$file")" = 1 ] ||
  fail "gate-selftest-digest did not write the one line \"$line\" to $file ($dir/passing.out)"
grep -qxF "gate-selftest-digest: $line written to $file" "$dir/passing.out" ||
  fail "gate-selftest-digest did not print what it wrote ($dir/passing.out)"

echo "$name: ok"
