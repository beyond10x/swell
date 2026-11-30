#!/bin/sh
# Planted defects of the lists the step test reads (Taskfile.yml, tasks test-split and
# test-split-check; story the-gate-test-steps-end-within-their-budget-on-a-loaded-node, cut 1):
# build-tests takes the lists before the clock and writes beside each binary's path its size
# and time of change; the step test refuses a list whose binary is not that file any more,
# by equality and not by the order of the times, so a stale list is refused also when the
# list was touched after its binary or both changed within the same second.
# No test runs and nothing is built: the tree and the stub cargo of
# tests/gate/test-runs-each-test-once-at-one-opt-level.sh (the function split_tree of
# tests/gate/fixtures/split-tree.sh), planted under .out/gate-tests/<name>/. Each case runs "task
# test-split" (the lists), changes files, then "task test":
# a. control: the binary of swell::main touched to a later time: refused;
# b. touched: the binary touched to a later time, then the three lists to a time after it (a
#    step that rewrites .out/): refused;
# c. same-second: the binary and the three lists touched to one and the same second: refused;
# d. same-time-other-size: the binary rewritten with other bytes and its old time put back: refused;
# e. no-lists: no lists at all: refused, naming .out/test-list-all.json;
# f. unchanged: nothing changed: task test runs both runs.
# A refusal is a non-zero exit with no test run and the line "test: ... is not the file the
# list was taken of ..." (e: "test: no .out/test-list-all.json; ...").
# Run from the repository root: sh tests/gate/test-refuses-a-list-of-another-binary.sh
unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE CARGO_TARGET_DIR SWELL_FULL_COUNTS SWELL_NO_STACK_TESTS STUB_DEFECT STUB_OPT1 STUB_LIST_COMPILE
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=test-refuses-a-list-of-another-binary
dir=.out/gate-tests/$name
rm -rf "$dir"
mkdir -p "$dir/bin" || { echo "$name: FAIL cannot make $dir"; exit 1; }
root=$(pwd)

fail() {
  echo "$name: FAIL $*"
  exit 1
}

[ -f Taskfile.yml ] && [ -f taskfiles/realm-room-tests.awk ] || fail "run it from the repository root"
. tests/gate/fixtures/split-tree.sh || fail "cannot read tests/gate/fixtures/split-tree.sh"
split_tree
bin=$run/target/stub-bins/swell__main
lists="$run/.out/test-list-all.json $run/.out/test-list-opt1.json $run/.out/test-list-opt0.json"

go() {
  id=$1
  shift
  : > "$dir/$id.log"
  STUB_LOG="$root/$dir/$id.log" PATH="$root/$dir/bin:$PATH" task -d "$run" "$@" > "$dir/$id.out" 2>&1
}
fresh() {
  rm -rf "$run/target/stub-bins" "$run/.out/test-list-"*
  go split test-split || fail "task test-split failed ($dir/split.out)"
  [ -f "$bin" ] || fail "task test-split made no binary $bin"
}
refused() {
  id=$1
  want=$2
  st=0
  go "$id" test || st=$?
  [ "$st" != 0 ] || fail "$id: task test exited 0 on a stale list ($dir/$id.out)"
  ! grep -q '^run ' "$dir/$id.log" || fail "$id: task test ran tests on a stale list ($dir/$id.log)"
  grep -qF "$want" "$dir/$id.out" || fail "$id: task test failed without \"$want\" ($dir/$id.out)"
  echo "$name: $id: refused: $(grep -m 1 -F "$want" "$dir/$id.out" | cut -c 1-160)"
}
stale='/target/stub-bins/swell__main, a test binary .out/test-list-all.json lists, is not the file the list was taken of'

# a. The binary rebuilt after the lists.
fresh
touch -t 209901010000 "$bin"
refused control "$stale"

# b. The binary rebuilt after the lists, then the lists touched after it.
fresh
touch -t 209901010000 "$bin"
# shellcheck disable=SC2086
touch -t 209901010001 $lists
refused touched "$stale"

# c. The binary and the lists in the same second.
fresh
# shellcheck disable=SC2086
touch -t 209901010000 "$bin" $lists
refused same-second "$stale"

# d. Other bytes in the binary, its old time put back.
fresh
touch -r "$bin" "$dir/time-of-bin"
printf 'other bytes\n' >> "$bin"
touch -r "$dir/time-of-bin" "$bin"
refused same-time-other-size "$stale"

# e. No lists at all.
rm -rf "$run/target/stub-bins" "$run/.out/test-list-"*
refused no-lists 'test: no .out/test-list-all.json; build-tests takes the lists of the step before gate-time-start (task test-split): run build-tests'

# f. Nothing changed.
fresh
go unchanged test || fail "unchanged: task test exited non-zero on the lists task test-split took ($dir/unchanged.out)"
[ "$(grep -c '^run ' "$dir/unchanged.log")" = 2 ] || fail "unchanged: task test did not run both runs ($dir/unchanged.log)"

echo "$name: ok"
