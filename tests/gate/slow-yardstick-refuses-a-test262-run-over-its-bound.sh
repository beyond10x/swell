#!/bin/sh
# Planted defect of the yardstick of the lane slow (taskfiles/gate-time.yml, task
# slow-yardstick-check; story slow-test262-keeps-room-under-its-bound-on-the-slower-runner): a
# test262 run whose CPU seconds, counted in runs of the yardstick beside it ("swell-test262
# yardstick"), are over SLOW_YARDSTICK_BOUND is refused, naming both numbers; a run of the
# yardstick that failed is refused; a reading the machine could not make passes with a line
# that says so; on another CPU model than the bound's, or with no model read, no bound decides.
# No case runs: the script plants the reading "slow-yardstick <count cpu> <runs> <mean> <lowest>
# <highest>" that taskfiles/slow-yardstick.sh writes, in a directory of its own
# (.out/gate-tests/<name>/run) whose Taskfile.yml includes taskfiles/gate-time.yml, and the
# machine's CPU model as a cpuinfo file of its own (YARDSTICK_CPUINFO). The bound and its model
# are read from the defaults of slow-yardstick-check, the one place that holds them; none is
# copied here. Cases 1 to 9, 13 and 14 run on the bound's model.
# 1. A reading at the bound (the count's CPU seconds the bound times a run's): exits 0 and
#    prints "slow-yardstick slow-test262 <ratio> of <bound>: ...".
# 2. A reading 0.2 over the bound on the bound's model: exits non-zero and prints
#    "slow-yardstick: the test262 run took <ratio> runs of the yardstick's CPU seconds, over the
#    bound of <bound>".
# 3. "slow-yardstick not read: <reason>": exits 0 and prints "slow-yardstick slow-test262: not
#    read (<reason>); no bound decides".
# 4. No reading file: exits non-zero, naming the file.
# 5. A ratio over the bound only before the rounding to one decimal (the bound plus 0.04):
#    exits 0 and prints the bound as the ratio; the check compares the rounded ratio.
# 6. A ratio over the bound by 0.06, which rounds to 0.1 over: exits non-zero.
# 7. A reading of 5 fields (no highest run): exits non-zero, saying the file holds no reading.
# 8. SLOW_YARDSTICK_BOUND=abc with a reading at the bound: exits non-zero, saying the bound is
#    not a number.
# 9. "slow-yardstick failed: a run of the yardstick exited 1": exits non-zero and prints
#    "slow-yardstick: a run of the yardstick exited 1".
# 10. The reading of case 2 on another model: exits 0, prints the reading line and then
#    "slow-yardstick slow-test262: the bound <bound> was read on <bound's model>; this machine
#    is <model>; no bound decides".
# 11. The same reading with no model read (no cpuinfo file): exits 0 and prints that line with
#    "cpu not read".
# 12. The failed run of case 9 on another model: exits non-zero, as on the bound's model.
# 13. A reading at the bound of 7 runs, one under the floor of 8, on the bound's model: exits
#    non-zero and prints "slow-yardstick: 7 runs of the yardstick ended while the test262 run
#    ran, under the floor of 8; a mean of fewer runs is no reading".
# 14. The same reading of 8 runs: exits 0 and prints the reading line.
# 15. The reading of case 13 on another model: exits non-zero with the same line; the floor
#    holds on every machine.
# Run from the repository root: sh tests/gate/slow-yardstick-refuses-a-test262-run-over-its-bound.sh
# The same output from task on any machine: no colour, and no "::error" line that go-task adds
# under GITHUB_ACTIONS (gate-selftest-is-colour-proof.sh checks this).
unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE CARGO_TARGET_DIR SLOW_YARDSTICK_BOUND YARDSTICK_FILE SLOW_YARDSTICK_MODEL YARDSTICK_CPUINFO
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
model=$(awk -F '"' '/SLOW_YARDSTICK_MODEL:.*default/ { print $2; exit }' taskfiles/gate-time.yml)
[ -n "$model" ] || fail "no default of SLOW_YARDSTICK_MODEL in taskfiles/gate-time.yml"
other="AMD EPYC 7763 64-Core Processor"
here=$(pwd)
printf 'processor\t: 0\nmodel name\t: %s\n\nprocessor\t: 1\nmodel name\t: %s\n' "$model" "$model" > "$dir/run/cpuinfo-bound" &&
  printf 'processor\t: 0\nmodel name\t: %s\n' "$other" > "$dir/run/cpuinfo-other" ||
  fail "cannot write the planted cpuinfo files"
# The machine's model: the cpuinfo file $cpuinfo (the bound's model unless a case says otherwise).
cpuinfo=$here/$dir/run/cpuinfo-bound
t() { task -d "$dir/run" slow-yardstick-check YARDSTICK_CPUINFO="$cpuinfo"; }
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
  fail "slow-yardstick-check exited 0 with a test262 run 0.2 over the bound of $bound on the bound's model, $model ($dir/over.out)"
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

# A run of the yardstick at 1.0000 CPU seconds, so that the ratio is the count's CPU seconds.
plant_one() {
  awk -v r="$1" 'BEGIN { printf "slow-yardstick %.2f 37 1.0000 0.9000 1.2000\n", r }' > "$reading"
}

plant_one "$(awk -v b="$bound" 'BEGIN { printf "%.2f", b + 0.04 }')"
t > "$dir/rounded.out" 2>&1 || fail "slow-yardstick-check refused a test262 run 0.04 over the bound of $bound, at it after the rounding ($dir/rounded.out)"
want=$(awk -v b="$bound" 'BEGIN { printf "slow-yardstick slow-test262 %.1f of %s: ", b, b }')
grep -qF "$want" "$dir/rounded.out" || fail "slow-yardstick-check printed no line starting \"$want\" ($dir/rounded.out)"

plant_one "$(awk -v b="$bound" 'BEGIN { printf "%.2f", b + 0.06 }')"
if t > "$dir/rounded-over.out" 2>&1; then
  fail "slow-yardstick-check exited 0 with a test262 run 0.06 over the bound of $bound ($dir/rounded-over.out)"
fi
want="slow-yardstick: the test262 run took $(awk -v b="$bound" 'BEGIN { printf "%.1f", b + 0.1 }') runs of the yardstick's CPU seconds, over the bound of $bound"
grep -qxF "$want" "$dir/rounded-over.out" || fail "slow-yardstick-check did not print \"$want\" ($dir/rounded-over.out)"

awk -v b="$bound" 'BEGIN { printf "slow-yardstick %.2f 37 1.0000 0.9000\n", b }' > "$reading"
if t > "$dir/five.out" 2>&1; then
  fail "slow-yardstick-check exited 0 with a reading of 5 fields ($dir/five.out)"
fi
grep -qF "holds no reading" "$dir/five.out" || fail "slow-yardstick-check did not say that a reading of 5 fields is none ($dir/five.out)"

plant "$bound"
if task -d "$dir/run" slow-yardstick-check SLOW_YARDSTICK_BOUND=abc YARDSTICK_CPUINFO="$cpuinfo" > "$dir/abc.out" 2>&1; then
  fail "slow-yardstick-check exited 0 with the bound abc ($dir/abc.out)"
fi
grep -qF "SLOW_YARDSTICK_BOUND abc is not a number" "$dir/abc.out" || fail "slow-yardstick-check did not say that the bound abc is not a number ($dir/abc.out)"

echo "slow-yardstick failed: a run of the yardstick exited 1" > "$reading"
if t > "$dir/failed.out" 2>&1; then
  fail "slow-yardstick-check exited 0 with a run of the yardstick that exited 1 ($dir/failed.out)"
fi
want="slow-yardstick: a run of the yardstick exited 1"
grep -qxF "$want" "$dir/failed.out" || fail "slow-yardstick-check did not print \"$want\" ($dir/failed.out)"

cpuinfo=$here/$dir/run/cpuinfo-other
plant "$over"
t > "$dir/other.out" 2>&1 || fail "slow-yardstick-check refused a test262 run 0.2 over the bound on another model, $other ($dir/other.out)"
want="slow-yardstick slow-test262 $over of $bound: "
grep -qF "$want" "$dir/other.out" || fail "slow-yardstick-check printed no line starting \"$want\" on another model ($dir/other.out)"
want="slow-yardstick slow-test262: the bound $bound was read on $model; this machine is $other; no bound decides"
grep -qxF "$want" "$dir/other.out" || fail "slow-yardstick-check did not print \"$want\" ($dir/other.out)"

cpuinfo=$here/$dir/run/no-cpuinfo
t > "$dir/no-model.out" 2>&1 || fail "slow-yardstick-check refused a test262 run 0.2 over the bound with no model read ($dir/no-model.out)"
want="slow-yardstick slow-test262: the bound $bound was read on $model; this machine is cpu not read; no bound decides"
grep -qxF "$want" "$dir/no-model.out" || fail "slow-yardstick-check did not print \"$want\" ($dir/no-model.out)"

cpuinfo=$here/$dir/run/cpuinfo-other
echo "slow-yardstick failed: a run of the yardstick exited 1" > "$reading"
if t > "$dir/failed-other.out" 2>&1; then
  fail "slow-yardstick-check exited 0 with a run of the yardstick that exited 1 on another model, $other ($dir/failed-other.out)"
fi
want="slow-yardstick: a run of the yardstick exited 1"
grep -qxF "$want" "$dir/failed-other.out" || fail "slow-yardstick-check did not print \"$want\" on another model ($dir/failed-other.out)"

# A reading at the bound of <runs> runs of 1.0000 CPU seconds.
plant_runs() {
  awk -v b="$bound" -v n="$1" 'BEGIN { printf "slow-yardstick %.2f %d 1.0000 0.9000 1.2000\n", b, n }' > "$reading"
}
floor_line="slow-yardstick: 7 runs of the yardstick ended while the test262 run ran, under the floor of 8; a mean of fewer runs is no reading"

cpuinfo=$here/$dir/run/cpuinfo-bound
plant_runs 7
if t > "$dir/seven.out" 2>&1; then
  fail "slow-yardstick-check exited 0 with a reading of 7 runs, under the floor of 8 ($dir/seven.out)"
fi
grep -qxF "$floor_line" "$dir/seven.out" || fail "slow-yardstick-check did not print \"$floor_line\" ($dir/seven.out)"

plant_runs 8
t > "$dir/eight.out" 2>&1 || fail "slow-yardstick-check refused a reading of 8 runs at the bound, at the floor ($dir/eight.out)"
want=$(awk -v b="$bound" 'BEGIN { printf "slow-yardstick slow-test262 %.1f of %s: ", b, b }')
grep -qF "$want" "$dir/eight.out" || fail "slow-yardstick-check printed no line starting \"$want\" for 8 runs ($dir/eight.out)"
! grep -qF "under the floor" "$dir/eight.out" || fail "slow-yardstick-check named the floor for a reading of 8 runs ($dir/eight.out)"

cpuinfo=$here/$dir/run/cpuinfo-other
plant_runs 7
if t > "$dir/seven-other.out" 2>&1; then
  fail "slow-yardstick-check exited 0 with a reading of 7 runs on another model, $other ($dir/seven-other.out)"
fi
grep -qxF "$floor_line" "$dir/seven-other.out" || fail "slow-yardstick-check did not print \"$floor_line\" on another model ($dir/seven-other.out)"

echo "$name: ok"
