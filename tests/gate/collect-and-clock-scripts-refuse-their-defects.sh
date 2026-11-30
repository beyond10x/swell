#!/bin/sh
# Planted defects of the gate's split of the collect mode and of its clock, against their two
# planted scripts (story the-gate-test-steps-end-within-their-budget-on-a-loaded-node):
# tests/gate/check-takes-no-nextest-list-inside-the-clock.sh and
# tests/gate/test-collect-runs-the-tests-of-its-rule.sh each run in a copy of the repository's
# task files with one defect planted and must fail:
#   A. lists-in-clock  the step test calls test-split in place of test-split-check, so the lists
#                      run inside the clock (Taskfile.yml): the clock script fails;
#   B. collect-all     test-collect runs every test of the mode, without -E and the rule
#                      (taskfiles/collect-mode.yml): the rule's script fails;
#   C. part-inverted   slow-test-collect runs the modules slow-tests runs and not the others
#                      (Taskfile.yml): the rule's script fails.
# Prints, per plant, "red" and the script's last line; fails when a script passes its defect
# or a plant changes nothing. Nothing is built; the scripts run the stub cargo or task --dry.
# Run from the repository root: sh tests/gate/collect-and-clock-scripts-refuse-their-defects.sh
unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE CARGO_TARGET_DIR COLLECT_GATE_FILTER COLLECT_GATE_COUNT
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=collect-and-clock-scripts-refuse-their-defects
dir=.out/gate-tests/$name
rm -rf "$dir"
mkdir -p "$dir" || { echo "$name: FAIL cannot make $dir"; exit 1; }

fail() {
  echo "$name: FAIL $*"
  exit 1
}

[ -f Taskfile.yml ] && [ -f taskfiles/collect-mode.yml ] || fail "run it from the repository root"

root_of() {
  root=$dir/$1/root
  mkdir -p "$root/tests/gate" "$root/.config" "$root/spec" "$root/conformance/test262" || fail "cannot make $root"
  cp Taskfile.yml "$root/" && cp -R taskfiles "$root/" && cp -R tests/gate/fixtures "$root/tests/gate/" &&
    cp tests/gate/check-takes-no-nextest-list-inside-the-clock.sh tests/gate/test-collect-runs-the-tests-of-its-rule.sh "$root/tests/gate/" &&
    cp .config/nextest.toml "$root/.config/" && cp spec/ess-inputs.yaml "$root/spec/" && cp conformance/test262/PIN "$root/conformance/test262/" || fail "cannot copy the tree into $root"
}
try() {
  id=$1
  script=$2
  st=0
  (cd "$dir/$id/root" && sh "tests/gate/$script") > "$dir/$id/out" 2>&1 || st=$?
  [ "$st" != 0 ] || fail "$id: $script passed its defect: $(tail -n 1 "$dir/$id/out")"
  echo "$name: $id: red: $(tail -n 1 "$dir/$id/out")"
}

# A. The step test takes its lists itself (test-split in place of test-split-check).
root_of lists-in-clock
awk '/^  [a-z0-9-]+:$/ { t = ($0 == "  test:") } t && $0 == "      - task: test-split-check" { print "      - task: test-split"; next } { print }' Taskfile.yml > "$root/Taskfile.yml"
! cmp -s Taskfile.yml "$root/Taskfile.yml" || fail "lists-in-clock: the plant changed nothing"
try lists-in-clock check-takes-no-nextest-list-inside-the-clock.sh

# B. test-collect runs every test of the mode (no -E of the rule).
root_of collect-all
sed 's/ --profile default -E {{shellQuote .COLLECT_GATE_FILTER}} > .out\/test-collect.log/ --profile default > .out\/test-collect.log/' taskfiles/collect-mode.yml > "$root/taskfiles/collect-mode.yml"
! cmp -s taskfiles/collect-mode.yml "$root/taskfiles/collect-mode.yml" || fail "collect-all: the plant changed nothing"
try collect-all test-collect-runs-the-tests-of-its-rule.sh

# C. slow-test-collect runs the modules slow-tests runs, not the others.
root_of part-inverted
sed 's/filter="binary_id(swell::main) \& not (\$terms)"/filter="binary_id(swell::main) \& ($terms)"/' Taskfile.yml > "$root/Taskfile.yml"
! cmp -s Taskfile.yml "$root/Taskfile.yml" || fail "part-inverted: the plant changed nothing"
try part-inverted test-collect-runs-the-tests-of-its-rule.sh

echo "$name: ok"
