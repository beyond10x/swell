#!/bin/sh
# Planted defect of the split of the step test (Taskfile.yml, tasks test, test-split and
# test-sum; story gate-test-steps-hold-the-budget-on-the-slower-runner, items 3 and 5): the
# step runs the tests of swell::main that taskfiles/realm-room-tests.awk -v rule=stack prints
# "other" at opt-level 1 (TEST_OPT1_ARGS, the profile collect without the feature,
# SWELL_NO_STACK_TESTS=1) with the other binaries of its packages, and every other test of
# the workspace at opt-level 0 (TEST_NEXTEST_ARGS), and every test runs once: from cargo
# nextest list it takes the tests of each run and those of the workspace without a filter, and
# fails, naming the test, when one is in not exactly one run. The lists are taken before the
# clock, by task test-split as the last command of build-tests, and the step reads them (task
# test-split-check), so each case below runs "task test-split test"; the stub answers the
# JSON lists with the path of each binary (tests/gate/fixtures/oneline-json.awk).
# No test runs and nothing is built: the script plants a tree of its own (the function
# split_tree of tests/gate/fixtures/split-tree.sh)
# (.out/gate-tests/<name>/run) with the repository's Taskfile.yml, whose TEST_OPT0_TESTS line it
# sets to the pair "swell-test262::main run::at_the_nesting_limit" (a test of a moved binary
# that stays at opt-level 0), and taskfiles/, a crate swell whose
# tests/deep.rs holds a test that calls stack_with_room( and one that does not and whose
# tests/plain.rs holds one test, whose tests/realm_padding.rs holds the test
# TEST_OPT1_PROFILE_TEST names (the run at opt-level 1 must hold it), and a stub cargo first on
# PATH. The stub answers cargo nextest list from the default-filter line of the --config-file it
# is given (the names after "test(=" of swell::main, the packages after "package(=", the pairs
# "binary_id(=<binary>) & test(=<test>)" left out of them; a line "not (...)" is the run at
# opt-level 0, no file the workspace, in JSON) over five tests of two binaries (swell::main
# and swell-test262::main, the second from the pair) and one test of swell::main that is
# ignored (in the JSON of the workspace only, as cargo nextest list leaves an ignored test
# out); it answers cargo nextest run with a Starting and a Summary line over the tests of its
# list and a JUnit file of its own per run, and logs each run's profile, target, guard and the
# names of swell::main in its default filter.
# 1. The split as it is: task test exits 0 and prints "test: swell::main 3 at opt-level 1, 1 at
#    opt-level 0", "test: 3 tests at opt-level 1, 2 at opt-level 0", one line "2 test
#    binaries: 5 passed, 0 failed, 1 ignored" for both runs (b and i from the list of the
#    workspace: its binaries, and its tests, the ignored one among them, less those passed and
#    failed), and the slowest tests of both runs (the JUnit file of the first run is kept
#    before the second writes its own); the run at opt-level 1 is the packages of
#    TEST_OPT1_ARGS in the profile collect with SWELL_NO_STACK_TESTS=1 and the three tests
#    printed other, the run at opt-level 0 is the workspace without the variable and without
#    those three.
# 2. The planted defect: the stub's list of the run at opt-level 1 drops
#    plain::outside_the_stack and adds deep::on_the_promised_stack, so one test is in neither
#    run and one is in both: task test fails, naming each, and the stub ran no test.
# 3. A failing test in the run at opt-level 1 (STUB_OPT1=fail): task test fails, both runs
#    ran, and the summed line reads "2 test binaries: 4 passed, 1 failed, 1 ignored".
# 4. A Compiling line in the log of the list at opt-level 1 (STUB_LIST_COMPILE=1): test-split
#    fails naming .out/test-list-opt1.txt.log, and the stub ran no test.
# 5. The step reads the lists the build phase took (story
#    the-gate-test-steps-end-within-their-budget-on-a-loaded-node, cut 1): after task
#    test-split, task test alone exits 0 and runs both runs; with the binary of swell::main
#    touched to a later time than its lists, task test fails, naming the binary and the list,
#    and runs no test; with no .out/test-list-bins.txt it fails, naming that file.
# Run from the repository root: sh tests/gate/test-runs-each-test-once-at-one-opt-level.sh
unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE CARGO_TARGET_DIR SWELL_FULL_COUNTS SWELL_NO_STACK_TESTS STUB_DEFECT STUB_OPT1 STUB_LIST_COMPILE
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=test-runs-each-test-once-at-one-opt-level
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

# 1. The split as it is.
: > "$dir/stub-split.log"
STUB_LOG="$root/$dir/stub-split.log" PATH="$root/$dir/bin:$PATH" task -d "$run" test-split test > "$dir/split.out" 2>&1 ||
  fail "task test exited non-zero on a split that runs each test once ($dir/split.out)"
grep -qxF 'test: swell::main 3 at opt-level 1, 1 at opt-level 0' "$dir/split.out" ||
  fail "task test did not print the tests of swell::main at each opt-level, 3 and 1 ($dir/split.out)"
grep -qxF 'test: 3 tests at opt-level 1, 2 at opt-level 0' "$dir/split.out" ||
  fail "task test did not print the tests of the workspace at each opt-level, 3 and 2 ($dir/split.out)"
grep -qxF '2 test binaries: 5 passed, 0 failed, 1 ignored' "$dir/split.out" ||
  fail "task test did not print one line of both runs, 2 binaries (the workspace's, swell::main once), 5 passed, 1 ignored (the test neither run ran) ($dir/split.out)"
[ "$(grep -c 'test binaries:' "$dir/split.out")" = 1 ] ||
  fail "task test printed not one line of counts ($dir/split.out)"
for slow in 'gate-slowest test 0.30 swell::main deep::on_any_stack' 'gate-slowest test 0.20 swell::main deep::on_the_promised_stack' 'gate-slowest test 0.10 swell-test262::main run::at_the_nesting_limit'; do
  grep -qxF "$slow" "$dir/split.out" || fail "task test did not print \"$slow\": the slowest tests are taken over both runs ($dir/split.out)"
done
high=$(grep '^run profile collect ' "$dir/stub-split.log")
low=$(grep '^run profile test ' "$dir/stub-split.log")
[ "$(grep -c '^run ' "$dir/stub-split.log")" = 2 ] || fail "the stub saw not two runs ($dir/stub-split.log)"
case "$high" in "run profile collect target packages guard 1 config-only deep::on_any_stack plain::outside_the_stack realm_padding::the_profile_keeps_debug_assertions_and_overflow_checks_on ") ;; *) fail "the run at opt-level 1 is not the packages of TEST_OPT1_ARGS in the profile collect with SWELL_NO_STACK_TESTS=1 and the three tests printed other: $high" ;; esac
case "$low" in "run profile test target workspace guard unset config-not deep::on_any_stack plain::outside_the_stack realm_padding::the_profile_keeps_debug_assertions_and_overflow_checks_on ") ;; *) fail "the run at opt-level 0 is not the workspace without SWELL_NO_STACK_TESTS and without the tests printed other: $low" ;; esac

# 2. The planted defect: one test in neither run, one in both.
: > "$dir/stub-defect.log"
STUB_DEFECT=1 STUB_LOG="$root/$dir/stub-defect.log" PATH="$root/$dir/bin:$PATH" task -d "$run" test-split test > "$dir/defect.out" 2>&1 &&
  fail "task test exited 0 with a test in neither run and one in both ($dir/defect.out)"
grep -qF 'test: swell::main plain::outside_the_stack is in neither run' "$dir/defect.out" ||
  fail "task test did not name the test in neither run ($dir/defect.out)"
grep -qF 'test: swell::main deep::on_the_promised_stack is in both runs' "$dir/defect.out" ||
  fail "task test did not name the test in both runs ($dir/defect.out)"
[ ! -s "$dir/stub-defect.log" ] || fail "task test ran tests although a test is in not exactly one run ($dir/stub-defect.log)"

# 3. A test of the run at opt-level 1 fails: the stub's run there prints "3 tests run: 2
#    passed, 1 failed" and exits 100.
: > "$dir/stub-fail.log"
STUB_OPT1=fail STUB_LOG="$root/$dir/stub-fail.log" PATH="$root/$dir/bin:$PATH" task -d "$run" test-split test > "$dir/fail.out" 2>&1 &&
  fail "task test exited 0 with a failed test in the run at opt-level 1 ($dir/fail.out)"
grep -qxF '2 test binaries: 4 passed, 1 failed, 1 ignored' "$dir/fail.out" ||
  fail "task test did not print the summed line with the failed test, 4 passed, 1 failed, 1 ignored (the failed one is not ignored) ($dir/fail.out)"
[ "$(grep -c '^run ' "$dir/stub-fail.log")" = 2 ] || fail "the run at opt-level 0 did not run after a failed run at opt-level 1 ($dir/stub-fail.log)"

# 4. The list of the run at opt-level 1 compiles: its log has a cargo Compiling line.
: > "$dir/stub-compile.log"
STUB_LIST_COMPILE=1 STUB_LOG="$root/$dir/stub-compile.log" PATH="$root/$dir/bin:$PATH" task -d "$run" test-split test > "$dir/compile.out" 2>&1 &&
  fail "task test exited 0 with a Compiling line in the log of the list at opt-level 1 ($dir/compile.out)"
grep -qF 'test: the list compiled 1 crate(s), which build-tests builds before it: swell (.out/test-list-opt1.txt.log)' "$dir/compile.out" ||
  fail "task test did not name the Compiling line of .out/test-list-opt1.txt.log ($dir/compile.out)"
[ ! -s "$dir/stub-compile.log" ] || fail "task test ran tests although its list at opt-level 1 compiled ($dir/stub-compile.log)"

# 5. The step reads the lists the build phase took.
: > "$dir/stub-read.log"
STUB_LOG="$root/$dir/stub-read.log" PATH="$root/$dir/bin:$PATH" task -d "$run" test-split > "$dir/read-split.out" 2>&1 ||
  fail "task test-split exited non-zero on a split that runs each test once ($dir/read-split.out)"
STUB_LOG="$root/$dir/stub-read.log" PATH="$root/$dir/bin:$PATH" task -d "$run" test > "$dir/read.out" 2>&1 ||
  fail "task test exited non-zero on the lists task test-split took before it ($dir/read.out)"
[ "$(grep -c '^run ' "$dir/stub-read.log")" = 2 ] || fail "task test did not run both runs on the lists task test-split took ($dir/stub-read.log)"
touch -t 209901010000 "$run/target/stub-bins/swell__main" || fail "cannot touch $run/target/stub-bins/swell__main"
: > "$dir/stub-newer.log"
STUB_LOG="$root/$dir/stub-newer.log" PATH="$root/$dir/bin:$PATH" task -d "$run" test > "$dir/newer.out" 2>&1 &&
  fail "task test exited 0 with a test binary newer than the lists that name it ($dir/newer.out)"
grep -qF '/target/stub-bins/swell__main, a test binary .out/test-list-all.json lists, is not the file the list was taken of (size and time then ' "$dir/newer.out" ||
  fail "task test did not name the binary that changed since its list and the list ($dir/newer.out)"
[ ! -s "$dir/stub-newer.log" ] || fail "task test ran tests with a test binary newer than its list ($dir/stub-newer.log)"
rm -f "$run/.out/test-list-bins.txt"
STUB_LOG="$root/$dir/stub-newer.log" PATH="$root/$dir/bin:$PATH" task -d "$run" test > "$dir/nobins.out" 2>&1 &&
  fail "task test exited 0 with no file of the binaries' paths ($dir/nobins.out)"
grep -qF 'test: no .out/test-list-bins.txt; build-tests takes the lists of the step before gate-time-start (task test-split): run build-tests' "$dir/nobins.out" ||
  fail "task test did not name the missing .out/test-list-bins.txt ($dir/nobins.out)"
[ ! -s "$dir/stub-newer.log" ] || fail "task test ran tests with no file of the binaries' paths ($dir/stub-newer.log)"

echo "$name: ok"
