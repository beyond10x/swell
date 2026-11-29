#!/bin/sh
# Planted defect of the yardstick of the lane slow (taskfiles/gate-time.yml, task
# slow-yardstick-check; story slow-test262-keeps-room-under-its-bound-on-the-slower-runner): a
# test262 run whose CPU seconds, counted in runs of the fixed script beside it, are over
# SLOW_YARDSTICK_BOUND is refused, naming both numbers; a reading the machine could not make
# passes with a line that says so.
# No case runs: the script plants the reading "slow-yardstick <count cpu> <runs> <mean> <lowest>
# <highest>" that taskfiles/slow-yardstick.sh writes, in a directory of its own
# (.out/gate-tests/<name>/run) whose Taskfile.yml includes taskfiles/gate-time.yml. The bound
# is read from the default of slow-yardstick-check, the one place that holds it; none is copied
# here.
# 1. A reading at the bound (the count's CPU seconds the bound times a run's): exits 0 and
#    prints "slow-yardstick slow-test262 <ratio> of <bound>: ...".
# 2. A reading 0.2 over the bound: exits non-zero and prints "slow-yardstick: the test262 run
#    took <ratio> runs of the yardstick's CPU seconds, over the bound of <bound>".
# 3. "slow-yardstick not read: <reason>": exits 0 and prints "slow-yardstick slow-test262: not
#    read (<reason>); no bound decides".
# 4. No reading file: exits non-zero, naming the file.
# Run from the repository root: sh tests/gate/slow-yardstick-refuses-a-test262-run-over-its-bound.sh
# The same output from task on any machine: no colour, and no "::error" line that go-task adds
# under GITHUB_ACTIONS (gate-selftest-is-colour-proof.sh checks this).
unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE CARGO_TARGET_DIR SLOW_YARDSTICK_BOUND YARDSTICK_FILE
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=slow-yardstick-refuses-a-test262-run-over-its-bound
dir=.out/gate-tests/$name
rm -rf "$dir"
mkdir -p "$dir/run/.out/test262" || { echo "$name: FAIL cannot make $dir"; exit 1; }

fail() {
  echo "$name: FAIL $*"
  exit 1
}

[ -f taskfiles/gate-time.yml ] || fail "no taskfiles/gate-time.yml"
bound=$(awk -F '"' '/SLOW_YARDSTICK_BOUND:.*default/ { print $2; exit }' taskfiles/gate-time.yml)
printf '%s\n' "$bound" | grep -Eqx '[0-9]+(\.[0-9]+)?' || fail "no default of SLOW_YARDSTICK_BOUND in taskfiles/gate-time.yml that is a number ($bound)"
printf "version: '3'\n\nincludes:\n  gate:\n    taskfile: %s\n    flatten: true\n" "$(pwd)/taskfiles/gate-time.yml" > "$dir/run/Taskfile.yml" ||
  fail "cannot write the planted Taskfile.yml"
t() { task -d "$dir/run" slow-yardstick-check; }
reading="$dir/run/.out/test262/yardstick"

# A run of the script at 2.0000 CPU seconds; the count at <ratio> times that.
plant() {
  awk -v r="$1" 'BEGIN { printf "slow-yardstick %.2f 37 2.0000 1.9000 2.2000\n", r * 2 }' > "$reading"
}

plant "$bound"
t > "$dir/at.out" 2>&1 || fail "slow-yardstick-check refused a test262 run at the bound of $bound ($dir/at.out)"
want=$(awk -v b="$bound" 'BEGIN { printf "slow-yardstick slow-test262 %.1f of %s: ", b, b }')
grep -qF "$want" "$dir/at.out" || fail "slow-yardstick-check printed no line starting \"$want\" ($dir/at.out)"

over=$(awk -v b="$bound" 'BEGIN { printf "%.1f", b + 0.2 }')
plant "$over"
if t > "$dir/over.out" 2>&1; then
  fail "slow-yardstick-check exited 0 with a test262 run 0.2 over the bound of $bound ($dir/over.out)"
fi
want="slow-yardstick: the test262 run took $over runs of the yardstick's CPU seconds, over the bound of $bound"
grep -qxF "$want" "$dir/over.out" || fail "slow-yardstick-check did not print \"$want\" ($dir/over.out)"

echo "slow-yardstick not read: no /proc/<pid>/stat to read CPU seconds from" > "$reading"
t > "$dir/not-read.out" 2>&1 || fail "slow-yardstick-check refused a reading the machine could not make ($dir/not-read.out)"
want="slow-yardstick slow-test262: not read (no /proc/<pid>/stat to read CPU seconds from); no bound decides"
grep -qxF "$want" "$dir/not-read.out" || fail "slow-yardstick-check did not print \"$want\" ($dir/not-read.out)"

rm -f "$reading"
if t > "$dir/none.out" 2>&1; then
  fail "slow-yardstick-check exited 0 with no reading ($dir/none.out)"
fi
grep -qF ".out/test262/yardstick" "$dir/none.out" || fail "slow-yardstick-check did not name the missing reading ($dir/none.out)"

echo "$name: ok"
