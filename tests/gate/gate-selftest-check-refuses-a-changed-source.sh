#!/bin/sh
# Planted defect of the task gate-selftest-check (Taskfile.yml; story
# the-gate-test-steps-keep-room-under-their-budget-on-the-forge): the gate runs the planted
# scripts of tests/gate/ no more; it compares the digest of their sources with the committed
# digest file, so a source changed without the digest written again must be refused.
# On a git repository of its own (GATE_ROOT), whose files are untracked, as git lists them too:
# a list tests/gate/sources.txt of tests/gate/ and Taskfile.yml, a workflow
# .github/workflows/slow.yml whose two paths blocks hold both, and a digest file made by
# taskfiles/gate-selftest-sources.sh. Then
#   1. unchanged, gate-selftest-check passes and prints that the digest equals the file;
#   2. a changed script under tests/gate/, 3. a new file under tests/gate/ and 4. a changed
#      Taskfile.yml each make it exit non-zero with the one line "gate-selftest-check: the
#      sources digest <new> differs from <old> in <file>; ...: run task gate-selftest-digest";
#   5. a changed file the list does not name (crates/swell/src/lib.rs) leaves it passing;
#   6. a workflow whose second paths block lacks tests/gate/** makes it fail naming the line;
#   7. no digest file makes it fail naming the task.
# Last, the repository's own list and .github/workflows/slow.yml agree
# (taskfiles/gate-selftest-sources.sh workflow), which the gate's check reads as well.
# Run from the repository root: sh tests/gate/gate-selftest-check-refuses-a-changed-source.sh
# The same output from task on any machine: no colour, and no "::error" line that go-task adds
# under GITHUB_ACTIONS (gate-selftest-is-colour-proof.sh checks this).
unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE GATE_ROOT GATE_SELFTEST_LIST GATE_SELFTEST_DIGEST GATE_SELFTEST_OUT GATE_SELFTEST_WORKFLOW
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=gate-selftest-check-refuses-a-changed-source
dir=.out/gate-tests/$name
root=$dir/root
rm -rf "$dir"
mkdir -p "$root/tests/gate" "$root/crates/swell/src" "$root/.github/workflows" || { echo "$name: FAIL cannot make $dir"; exit 1; }

fail() {
  echo "$name: FAIL $*"
  exit 1
}

[ -f taskfiles/gate-selftest-sources.sh ] || fail "run it from the repository root"
git -C "$root" init -q || fail "git init failed in $root"
printf 'tests/gate/\nTaskfile.yml\n' > "$root/tests/gate/sources.txt"
printf '#!/bin/sh\necho "a: ok"\n' > "$root/tests/gate/a.sh"
printf 'version: "3"\n' > "$root/Taskfile.yml"
printf 'pub fn answer() -> u32 {\n    42\n}\n' > "$root/crates/swell/src/lib.rs"
workflow() {
  # $1 the glob of tests/gate/ in the second block.
  printf '%s\n' 'on:' '  pull_request:' '    paths:' '      - "tests/gate/**"' '      - "Taskfile.yml"' \
    '  push:' '    branches: [main]' '    paths:' "      - \"$1\"" '      - "Taskfile.yml"' '  workflow_dispatch:' \
    > "$root/.github/workflows/slow.yml"
}
workflow 'tests/gate/**'
line=$(sh taskfiles/gate-selftest-sources.sh -C "$root" digest "$dir/made") || fail "the digest of the planted repository cannot be made: $line"
digest=${line##* }
[ "$line" = "tests/gate/sources.txt $digest" ] && [ ${#digest} -eq 64 ] || fail "the digest line is \"$line\""
printf '%s\n' "$line" > "$root/tests/gate/selftest.digest"

check() {
  # $1 the name of the run; the output goes to $dir/$1.out.
  task -d . gate-selftest-check GATE_ROOT="$root" GATE_SELFTEST_OUT="$dir/out-$1" > "$dir/$1.out" 2>&1
}
refused() {
  # $1 the name of the run, $2 what changed.
  if check "$1"; then fail "gate-selftest-check exited 0 with $2 ($dir/$1.out)"; fi
  grep -qE "^gate-selftest-check: the sources digest [0-9a-f]{64} differs from $digest in tests/gate/selftest.digest; a source of the planted scripts changed \(listed in $dir/out-$1/sources.txt\): run task gate-selftest-digest$" "$dir/$1.out" ||
    fail "gate-selftest-check did not name both digests and the task for $2 ($dir/$1.out)"
}

check base || fail "gate-selftest-check on the unchanged repository exited non-zero ($dir/base.out)"
grep -qxF "gate-selftest-check: 3 sources of the planted scripts (tests/gate/sources.txt); digest $digest equals tests/gate/selftest.digest" "$dir/base.out" ||
  fail "gate-selftest-check on the unchanged repository printed no equal digest line over its 3 sources ($dir/base.out)"

printf '#!/bin/sh\necho "a: ok"\nexit 0\n' > "$root/tests/gate/a.sh"
refused script "a changed script under tests/gate/"
printf '#!/bin/sh\necho "a: ok"\n' > "$root/tests/gate/a.sh"

printf '#!/bin/sh\necho "b: ok"\n' > "$root/tests/gate/b.sh"
refused new "a new script under tests/gate/"
rm -f "$root/tests/gate/b.sh"

printf 'version: "3"\ntasks: {}\n' > "$root/Taskfile.yml"
refused taskfile "a changed Taskfile.yml"
printf 'version: "3"\n' > "$root/Taskfile.yml"

printf 'pub fn answer() -> u32 {\n    43\n}\n' > "$root/crates/swell/src/lib.rs"
check engine || fail "gate-selftest-check refused a change of crates/swell/src/lib.rs, which the list does not name ($dir/engine.out)"

workflow 'crates/**'
if check workflow; then fail "gate-selftest-check exited 0 with a workflow whose push block lacks tests/gate/** ($dir/workflow.out)"; fi
grep -qF "has no path \"tests/gate/**\" (or a directory glob above it) for the line tests/gate/ of tests/gate/sources.txt in its paths block 2" "$dir/workflow.out" ||
  fail "gate-selftest-check did not name the line tests/gate/ missing from the workflow's second paths block ($dir/workflow.out)"
workflow 'tests/gate/**'

rm -f "$root/tests/gate/selftest.digest"
if check none; then fail "gate-selftest-check exited 0 without a digest file ($dir/none.out)"; fi
grep -qxF "gate-selftest-check: no digest file tests/gate/selftest.digest: run task gate-selftest-digest" "$dir/none.out" ||
  fail "gate-selftest-check did not name the missing digest file and the task ($dir/none.out)"

sh taskfiles/gate-selftest-sources.sh workflow .github/workflows/slow.yml > "$dir/repository.out" 2>&1 ||
  fail "tests/gate/sources.txt and .github/workflows/slow.yml do not agree ($dir/repository.out)"

echo "$name: ok"
