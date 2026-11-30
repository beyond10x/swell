#!/bin/sh
# Planted defect of the clock of the gate's test steps (Taskfile.yml, tasks check, build-tests,
# test, test-split and test-split-check; story
# the-gate-test-steps-end-within-their-budget-on-a-loaded-node, cut 1): build-tests takes the
# lists of the step test last (task test-split, three cargo nextest list calls), before
# gate-time-start, and the step test reads them (task test-split-check), so no cargo nextest
# list runs inside the clock. Before, the step test called test-split itself and the lists
# took 3.7 s and 4 CPU seconds of the test steps on the build node.
# No test runs and nothing is built.
# 1. task --dry --verbose check in the repository root (go-task prints each task it starts and
#    each command, and runs none): a command "cargo nextest list --..." is printed before the
#    task gate-time-start starts, and none after it.
# 2. The same on a planted copy of Taskfile.yml whose step test calls test-split in place of
#    test-split-check, as the step did before: the check of point 1 refuses it, naming the
#    count of list commands inside the clock.
# Run from the repository root: sh tests/gate/check-takes-no-nextest-list-inside-the-clock.sh
unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE CARGO_TARGET_DIR
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=check-takes-no-nextest-list-inside-the-clock
dir=.out/gate-tests/$name
rm -rf "$dir"
mkdir -p "$dir/run" || { echo "$name: FAIL cannot make $dir"; exit 1; }

fail() {
  echo "$name: FAIL $*"
  exit 1
}

[ -f Taskfile.yml ] && [ -d taskfiles ] || fail "run it from the repository root"

# clock <dry-run output>: exit 0 when a list command is printed before gate-time-start starts
# and none after it; else print why and exit 1.
clock() {
  LC_ALL=C awk '
    /^task: "gate-time-start" started/ { start = 1 }
    /cargo nextest list --/ { if (start) inside++; else before++ }
    END {
      if (!start) { print "no task gate-time-start started"; exit 1 }
      if (!before) { print "no cargo nextest list before gate-time-start"; exit 1 }
      if (inside) { print inside " cargo nextest list command(s) after gate-time-start"; exit 1 }
    }
  ' "$1"
}

# 1. The tree's check.
task --dry --verbose check > "$dir/dry.out" 2>&1 || fail "task --dry --verbose check exited non-zero ($dir/dry.out)"
why=$(clock "$dir/dry.out") || fail "check takes a nextest list inside the clock or none before it: $why ($dir/dry.out)"

# 2. A planted step test that takes its lists itself.
cp -R taskfiles "$dir/run/taskfiles" || fail "cannot copy taskfiles"
mkdir -p "$dir/run/spec" "$dir/run/conformance/test262" || fail "cannot make $dir/run/spec"
cp spec/ess-inputs.yaml "$dir/run/spec/" || fail "cannot copy spec/ess-inputs.yaml"
cp conformance/test262/PIN "$dir/run/conformance/test262/" || fail "cannot copy conformance/test262/PIN"
LC_ALL=C awk '
  /^  [a-z0-9-]+:$/ { intest = ($0 == "  test:") }
  intest && $0 == "      - task: test-split-check" { print "      - task: test-split"; moved++; next }
  { print }
  END { exit moved != 1 }
' Taskfile.yml > "$dir/run/Taskfile.yml" || fail "the step test of Taskfile.yml holds no line \"      - task: test-split-check\" to plant test-split in"
task -d "$dir/run" --dry --verbose check > "$dir/planted.out" 2>&1 || fail "task --dry --verbose check exited non-zero on the planted copy ($dir/planted.out)"
if why=$(clock "$dir/planted.out"); then
  fail "the clock check passed a step test that takes its lists itself ($dir/planted.out)"
fi
case "$why" in *" cargo nextest list command(s) after gate-time-start") ;; *) fail "the clock check refused the planted step for another reason: $why ($dir/planted.out)" ;; esac

echo "$name: ok"
