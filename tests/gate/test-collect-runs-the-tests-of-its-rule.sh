#!/bin/sh
# Planted defects of the collect mode's split between the gate and the lane slow
# (taskfiles/collect-mode.yml, COLLECT_GATE_FILTER and task test-collect; Taskfile.yml, task
# slow-test-collect; story the-gate-test-steps-end-within-their-budget-on-a-loaded-node, cut 2):
# the gate's test-collect runs the tests COLLECT_GATE_FILTER keeps and refuses a caller's
# value of it, and the lane runs every test of the mode: the library's and those of the
# modules that read SWELL_FULL_COUNTS or call stack_with_room in slow-tests, every other test
# of swell::main in slow-test-collect, at the gate's counts, with the doc tests of the mode.
# No test runs and nothing is built: the script plants a tree of its own
# (.out/gate-tests/<name>/run) with the repository's Taskfile.yml and taskfiles/, a crate swell
# whose library and tests/deep.rs read SWELL_FULL_COUNTS (deep.rs: a stack test and another),
# whose tests/plain.rs, tests/tracing.rs and tests/realm_padding.rs (the test
# TEST_OPT1_PROFILE_TEST names) read neither, and the stub cargo of
# tests/gate/fixtures/cargo-stub.sh first on PATH, over eight tests: two of the library (one
# under heap::) and six of swell::main.
# 1. task test-collect exits 0, its run is the profile collect with the feature and "-E" and
#    the value of COLLECT_GATE_FILTER's line in taskfiles/collect-mode.yml, and it ran exactly
#    the three tests the rule keeps: the library's heap::collect::tests::marks_roots (under
#    heap::), swell::main tracing::writes_lines (the module tracing) and swell::main
#    plain::a_value_survives_a_collection (its name holds surviv).
# 2. task test-collect COLLECT_GATE_FILTER='all()' either exits non-zero with "test-collect:
#    COLLECT_GATE_FILTER=all() is not the value <taskfiles/collect-mode.yml> defines" and runs
#    nothing, or runs exactly the three tests of case 1 (the value is not taken).
# 3. task slow-test-collect with SWELL_FULL_COUNTS=1 in its environment exits 0; its run is
#    COLLECT_MAIN with "-E" "binary_id(swell::main) & not (<the term of deep>)" and
#    SWELL_FULL_COUNTS unset; it ran the four tests of swell::main outside deep; it ran the doc
#    tests of swell with the feature in the profile collect and prints "slow-test-collect doc:
#    1 test suites: 1 passed, 0 failed, 0 ignored".
# 4. task slow-tests, then task slow-test-collect SLOW_COLLECT=lane: both exit 0, and the tests
#    the collect mode ran in the two of them with those of case 1 are all eight, and those of
#    the two alone are all eight too.
# 5. The same with .out/slow-tests-collect.filter emptied (slow-tests' collect mode would run
#    none of deep): slow-test-collect SLOW_COLLECT=lane exits non-zero with "slow-test-collect:
#    the modules of slow-tests' collect mode (.out/slow-tests-collect.filter) differ from this
#    part's" and runs nothing.
# 6. In the lane, a Compiling line in its run (STUB_COMPILE=collect, STUB_COMPILE_MATCH=main):
#    it exits non-zero with "slow-test-collect: compiled 1 crate(s), which the build collect of
#    slow-collect-start builds before the run: swell (.out/slow-test-collect.log)".
# 7. In the lane, with .out/slow-tests-collect.lib emptied (slow-tests ran no library test in
#    the collect mode): it exits non-zero with "slow-test-collect: slow-tests ran no library
#    tests in the collect mode ..." and runs nothing.
# Run from the repository root: sh tests/gate/test-collect-runs-the-tests-of-its-rule.sh
unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE CARGO_TARGET_DIR SWELL_FULL_COUNTS SWELL_NO_STACK_TESTS SLOW_COLLECT COLLECT_GATE_FILTER STUB_BUILD STUB_BUILD_MATCH STUB_COMPILE STUB_COMPILE_MATCH STUB_COMPILE_LIST STUB_DROP STUB_DOUBLE STUB_FAIL
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=test-collect-runs-the-tests-of-its-rule
dir=.out/gate-tests/$name
rm -rf "$dir"
mkdir -p "$dir/bin" || { echo "$name: FAIL cannot make $dir"; exit 1; }
root=$(pwd)

fail() {
  echo "$name: FAIL $*"
  exit 1
}

[ -f Taskfile.yml ] && [ -f taskfiles/collect-mode.yml ] || fail "run it from the repository root"
rule=$(sed -n 's/^  COLLECT_GATE_FILTER: //p' taskfiles/collect-mode.yml)
[ -n "$rule" ] || fail "taskfiles/collect-mode.yml has no line \"  COLLECT_GATE_FILTER: <filterset>\""
cp tests/gate/fixtures/cargo-stub.sh "$dir/bin/cargo" && cp tests/gate/fixtures/nextest-filter.awk "$dir/bin/" && chmod +x "$dir/bin/cargo" ||
  fail "cannot copy the stub cargo of tests/gate/fixtures"

run="$dir/run"
mkdir -p "$run/crates/swell/tests/support" "$run/crates/swell/src" "$run/.out" "$run/.config" || fail "cannot make $run"
cp "$root/Taskfile.yml" "$run/Taskfile.yml" || fail "cannot copy Taskfile.yml"
cp -R "$root/taskfiles" "$run/taskfiles" || fail "cannot copy taskfiles"
cp "$root/.config/nextest.toml" "$run/.config/" || fail "cannot copy .config/nextest.toml"
# Files the task files read when they load (taskfiles/spec.yml, taskfiles/test262*.yml).
mkdir -p "$run/spec" "$run/conformance/test262" || fail "cannot make $run/spec"
cp "$root/spec/ess-inputs.yaml" "$run/spec/" || fail "cannot copy spec/ess-inputs.yaml"
cp "$root/conformance/test262/PIN" "$run/conformance/test262/" || fail "cannot copy conformance/test262/PIN"
printf '[package]\nname = "swell"\n' > "$run/crates/swell/Cargo.toml"
printf '// a unit test reads SWELL_FULL_COUNTS\n' > "$run/crates/swell/src/lib.rs"
printf 'mod deep;\nmod plain;\nmod realm_padding;\nmod support;\nmod tracing;\n' > "$run/crates/swell/tests/main.rs"
printf 'pub fn stack_with_room(bytes: usize) -> usize {\n    bytes / 8 * 7\n}\n' > "$run/crates/swell/tests/support/host.rs"
printf '%s\n' \
  'fn count() -> u32 {' \
  '    if std::env::var("SWELL_FULL_COUNTS").is_ok() { 1000 } else { 10 }' \
  '}' \
  '' \
  '#[test]' \
  'fn runs_on_the_promised_stack() {' \
  '    let _ = stack_with_room(1 << 20);' \
  '}' \
  '' \
  '#[test]' \
  'fn runs_on_any_stack() {' \
  '    assert!(count() > 0);' \
  '}' > "$run/crates/swell/tests/deep.rs"
printf '#[test]\nfn adds() {\n    assert_eq!(1 + 1, 2);\n}\n\n#[test]\nfn a_value_survives_a_collection() {\n    assert_eq!(2 + 2, 4);\n}\n' > "$run/crates/swell/tests/plain.rs"
printf '#[test]\nfn writes_lines() {\n    assert_eq!(3 + 3, 6);\n}\n' > "$run/crates/swell/tests/tracing.rs"
printf '#[test]\nfn the_profile_keeps_debug_assertions_and_overflow_checks_on() {\n    assert!(cfg!(debug_assertions));\n}\n' > "$run/crates/swell/tests/realm_padding.rs"
printf '%s\n' \
  'swell heap::collect::tests::marks_roots' \
  'swell object::tests::reads_a_key' \
  'swell::main deep::runs_on_the_promised_stack' \
  'swell::main deep::runs_on_any_stack' \
  'swell::main plain::adds' \
  'swell::main plain::a_value_survives_a_collection' \
  'swell::main realm_padding::the_profile_keeps_debug_assertions_and_overflow_checks_on' \
  'swell::main tracing::writes_lines' > "$run/stub-tests"
LC_ALL=C sort "$run/stub-tests" > "$dir/all.txt"

# go <case> <task arguments...>: run task in the planted tree, the stub logging to stub-<case>.log.
go() {
  case_=$1
  shift
  : > "$dir/stub-$case_.log"
  STUB_TESTS="$root/$run/stub-tests" STUB_LOG="$root/$dir/stub-$case_.log" PATH="$root/$dir/bin:$PATH" task -d "$run" "$@" > "$dir/$case_.out" 2>&1
}
# collected <log>: the tests the runs with the feature collect-every-safe-point ran, sorted.
collected() {
  awk '/^run / { f = ($0 ~ / features=collect-every-safe-point /) } /^ran / && f { print $3, $4 }' "$1" | LC_ALL=C sort -u
}

# 1. The gate's test-collect runs the tests of the rule.
go gate test-collect || fail "task test-collect exited non-zero ($dir/gate.out)"
line=$(grep '^run ' "$dir/stub-gate.log")
[ "$(printf '%s\n' "$line" | grep -c .)" = 1 ] || fail "the stub saw not one run of task test-collect ($dir/stub-gate.log)"
case "$line" in *" profile=collect features=collect-every-safe-point "*) ;; *) fail "the run of task test-collect is not the profile collect with the feature: $line" ;; esac
case "$line" in *" -E $rule"|*" -E $rule "*) ;; *) fail "the run of task test-collect does not take -E and the line COLLECT_GATE_FILTER of taskfiles/collect-mode.yml: $line" ;; esac
printf '%s\n' 'swell heap::collect::tests::marks_roots' 'swell::main plain::a_value_survives_a_collection' 'swell::main tracing::writes_lines' | LC_ALL=C sort > "$dir/gate-want.txt"
collected "$dir/stub-gate.log" > "$dir/gate-ran.txt"
cmp -s "$dir/gate-want.txt" "$dir/gate-ran.txt" || fail "task test-collect did not run exactly the three tests of the rule ($dir/gate-ran.txt, $dir/gate-want.txt)"
grep -qxF 'test-collect: 2 test binaries: 3 passed, 0 failed, 0 ignored' "$dir/gate.out" || fail "task test-collect did not count 3 passed in 2 binaries ($dir/gate.out)"

# 2. A caller's value of the rule: refused, or not taken (go-task 3.54 gives the vars of a
#    flattened include the file's value over the command line's).
if go caller test-collect 'COLLECT_GATE_FILTER=all()'; then
  collected "$dir/stub-caller.log" > "$dir/caller-ran.txt"
  cmp -s "$dir/gate-want.txt" "$dir/caller-ran.txt" ||
    fail "task test-collect exited 0 with a caller's COLLECT_GATE_FILTER and did not run exactly the three tests of the rule ($dir/caller-ran.txt)"
else
  grep -qF 'test-collect: COLLECT_GATE_FILTER=all() is not the value ' "$dir/caller.out" ||
    fail "task test-collect failed with a caller's COLLECT_GATE_FILTER without refusing it ($dir/caller.out)"
  ! grep -q '^run ' "$dir/stub-caller.log" || fail "task test-collect ran tests with a caller's COLLECT_GATE_FILTER ($dir/stub-caller.log)"
fi

# 3. The lane's part, run alone.
export SWELL_FULL_COUNTS=1
go part slow-test-collect || fail "task slow-test-collect exited non-zero ($dir/part.out)"
unset SWELL_FULL_COUNTS
line=$(grep '^run ' "$dir/stub-part.log")
case "$line" in *" profile=collect features=collect-every-safe-point full=[unset] "*) ;; *) fail "the run of task slow-test-collect is not the profile collect with the feature and SWELL_FULL_COUNTS unset: $line" ;; esac
case "$line" in *" --test main "*"-E binary_id(swell::main) & not ((binary_id(swell::main) & test(/^deep::/)))"*) ;; *) fail "the run of task slow-test-collect is not COLLECT_MAIN with -E \"binary_id(swell::main) & not (<the term of deep>)\": $line" ;; esac
printf '%s\n' 'swell::main plain::adds' 'swell::main plain::a_value_survives_a_collection' 'swell::main realm_padding::the_profile_keeps_debug_assertions_and_overflow_checks_on' 'swell::main tracing::writes_lines' | LC_ALL=C sort > "$dir/part-want.txt"
collected "$dir/stub-part.log" > "$dir/part-ran.txt"
cmp -s "$dir/part-want.txt" "$dir/part-ran.txt" || fail "task slow-test-collect did not run exactly the four tests of swell::main outside deep ($dir/part-ran.txt)"
grep -q '^doc .* args: test --locked -p swell --features collect-every-safe-point .*--profile collect --doc' "$dir/stub-part.log" ||
  fail "task slow-test-collect did not run the doc tests of swell with the feature in the profile collect ($dir/stub-part.log)"
grep -qxF 'slow-test-collect doc: 1 test suites: 1 passed, 0 failed, 0 ignored' "$dir/part.out" || fail "task slow-test-collect did not print the doc tests' line ($dir/part.out)"

# 4. The lane: slow-tests, then the part; the collect mode ran every test.
go lane slow-tests || fail "task slow-tests exited non-zero ($dir/lane.out)"
cp "$dir/stub-lane.log" "$dir/stub-lane-tests.log"
go lane slow-test-collect SLOW_COLLECT=lane || fail "task slow-test-collect SLOW_COLLECT=lane exited non-zero after slow-tests ($dir/lane.out)"
{ collected "$dir/stub-gate.log"; collected "$dir/stub-lane-tests.log"; collected "$dir/stub-lane.log"; } | LC_ALL=C sort -u > "$dir/every-ran.txt"
cmp -s "$dir/all.txt" "$dir/every-ran.txt" || fail "the collect mode of the gate and the lane did not run every test ($dir/every-ran.txt, $dir/all.txt)"
{ collected "$dir/stub-lane-tests.log"; collected "$dir/stub-lane.log"; } | LC_ALL=C sort -u > "$dir/lane-ran.txt"
cmp -s "$dir/all.txt" "$dir/lane-ran.txt" || fail "the collect mode of the lane alone did not run every test ($dir/lane-ran.txt, $dir/all.txt)"
cp "$run/.out/slow-tests-collect.filter" "$dir/filter.txt" || fail "slow-tests wrote no .out/slow-tests-collect.filter"

# 5. slow-tests' modules differ from the part's.
: > "$run/.out/slow-tests-collect.filter"
if go differ slow-test-collect SLOW_COLLECT=lane; then fail "task slow-test-collect exited 0 with modules of slow-tests that differ from its own ($dir/differ.out)"; fi
grep -qF "slow-test-collect: the modules of slow-tests' collect mode (.out/slow-tests-collect.filter) differ from this part's" "$dir/differ.out" ||
  fail "task slow-test-collect did not name the modules that differ ($dir/differ.out)"
! grep -q '^run ' "$dir/stub-differ.log" || fail "task slow-test-collect ran tests with modules that differ ($dir/stub-differ.log)"
cp "$dir/filter.txt" "$run/.out/slow-tests-collect.filter"

# 6. In the lane, its run compiles.
if STUB_COMPILE=collect STUB_COMPILE_MATCH=main go compile slow-test-collect SLOW_COLLECT=lane; then fail "task slow-test-collect exited 0 with a Compiling line in its run ($dir/compile.out)"; fi
grep -qxF 'slow-test-collect: compiled 1 crate(s), which the build collect of slow-collect-start builds before the run: swell (.out/slow-test-collect.log)' "$dir/compile.out" ||
  fail "task slow-test-collect did not name the Compiling line of .out/slow-test-collect.log ($dir/compile.out)"

unset STUB_COMPILE STUB_COMPILE_MATCH

# 7. In the lane, slow-tests ran no library test in the collect mode.
cp "$run/.out/slow-tests-collect.lib" "$dir/lib.txt" || fail "slow-tests wrote no .out/slow-tests-collect.lib"
: > "$run/.out/slow-tests-collect.lib"
if go nolib slow-test-collect SLOW_COLLECT=lane; then fail "task slow-test-collect exited 0 after a slow-tests that ran no library test in the collect mode ($dir/nolib.out)"; fi
grep -qF 'slow-test-collect: slow-tests ran no library tests in the collect mode (.out/slow-tests-collect.lib is empty' "$dir/nolib.out" ||
  fail "task slow-test-collect did not name the empty .out/slow-tests-collect.lib ($dir/nolib.out)"
! grep -q '^run ' "$dir/stub-nolib.log" || fail "task slow-test-collect ran tests after a slow-tests that ran no library test in the collect mode ($dir/stub-nolib.log)"
cp "$dir/lib.txt" "$run/.out/slow-tests-collect.lib"

echo "$name: ok"
