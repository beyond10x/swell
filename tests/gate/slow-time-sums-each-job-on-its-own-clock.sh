#!/bin/sh
# The lane slow runs as three jobs (the operator's choices of 2026-12-01, story
# the-lane-slow-fits-its-bound-on-the-slower-runner-with-seventeen-slices): task slow runs the
# task of each job one after the other in one task process, as the forge runs each job on a
# runner of its own. Each job starts its own clock (gate-time-start) and ends with its own
# slow-time-sum (taskfiles/gate-time.yml) with SLOW_JOB naming the job, so each job's line
# "slow-time lane <s> of <bound>, ..." holds that job's parts only and the line before it says
# which job it is: "slow-job <job>, parts <part> ...".
# No part runs: as slow-time-refuses-a-clock-of-another-run.sh, in a directory of its own whose
# Taskfile.yml includes taskfiles/gate-time.yml.
#   1. A task lane of the planted Taskfile.yml calls the tasks job-a (one timed part, part-a),
#      job-b (two, part-b1 and part-b2) and job-c (one, part-c), each of them gate-time-start,
#      its parts' gate-time lines with LABEL slow-time and slow-time-sum with SLOW_JOB a, b or c.
#      It exits 0 and prints three lines "slow-time lane ...", the first right after "slow-job
#      a, parts part-a", the second right after "slow-job b, parts part-b1 part-b2", the third
#      right after "slow-job c, parts part-c" (a later job's sum holds no line of an earlier
#      one), and three lines "slow-time clock ...".
#   2. slow-time-sum without SLOW_JOB prints no line "slow-job ...", as a lane of one job did.
#   3. A job-b whose part-b1 is planted over the part bound (SLOW_PART_BUDGET=0.5 and a part
#      of 1 s) fails in job b after job a passed: the first job's line is printed, the
#      second job's refusal names part-b1, and job c does not run.
# Run from the repository root: sh tests/gate/slow-time-sums-each-job-on-its-own-clock.sh
unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE CARGO_TARGET_DIR SLOW_LANE_BUDGET SLOW_PART_BUDGET SLOW_JOB
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=slow-time-sums-each-job-on-its-own-clock
dir=.out/gate-tests/$name
rm -rf "$dir"
mkdir -p "$dir/run" || { echo "$name: FAIL cannot make $dir"; exit 1; }

fail() {
  echo "$name: FAIL $*"
  exit 1
}

[ -f taskfiles/gate-time.yml ] || fail "no taskfiles/gate-time.yml"
lane=$(awk -F '"' '/SLOW_LANE_BUDGET:.*default/ { print $2; exit }' taskfiles/gate-time.yml)
[ -n "$lane" ] || fail "no default of SLOW_LANE_BUDGET in taskfiles/gate-time.yml"
printf "version: '3'\n\nincludes:\n  gate:\n    taskfile: %s\n    flatten: true\n" "$(pwd)/taskfiles/gate-time.yml" > "$dir/run/Taskfile.yml" ||
  fail "cannot write the planted Taskfile.yml"
printf '%s\n' '' 'tasks:' \
  '  lane:' '    cmds:' '      - task: job-a' '      - task: job-b' '      - task: job-c' \
  '  job-a:' '    cmds:' '      - task: gate-time-start' '      - task: gate-time' \
  '        vars: {STEP: part-a, LABEL: slow-time}' '      - task: slow-time-sum' '        vars: {SLOW_JOB: a}' \
  '  job-b:' '    cmds:' '      - task: gate-time-start' '      - sleep {{.B1_SECS | default "0"}}' '      - task: gate-time' \
  '        vars: {STEP: part-b1, LABEL: slow-time}' '      - task: gate-time' \
  '        vars: {STEP: part-b2, LABEL: slow-time}' '      - task: slow-time-sum' '        vars: {SLOW_JOB: b}' \
  '  job-c:' '    cmds:' '      - task: gate-time-start' '      - task: gate-time' \
  '        vars: {STEP: part-c, LABEL: slow-time}' '      - task: slow-time-sum' '        vars: {SLOW_JOB: c}' \
  '  alone:' '    cmds:' '      - task: gate-time-start' '      - task: gate-time' \
  '        vars: {STEP: part-a, LABEL: slow-time}' '      - task: slow-time-sum' >> "$dir/run/Taskfile.yml" ||
  fail "cannot write the planted lane"
t() { task -d "$dir/run" "$@"; }

# 1. Three jobs in one task process: three sums, each after its job's line.
t lane > "$dir/lane.out" 2>&1 || fail "a lane of three jobs in one task process was refused ($dir/lane.out)"
[ "$(grep -c '^slow-time lane ' "$dir/lane.out")" = 3 ] || fail "the lane of three jobs did not print three lines \"slow-time lane ...\" ($dir/lane.out)"
[ "$(grep -c '^slow-time clock ' "$dir/lane.out")" = 3 ] || fail "the lane of three jobs did not print three lines \"slow-time clock ...\" ($dir/lane.out)"
awk '
  /^slow-time lane / { n++; if (n == 1 && prev == "slow-job a, parts part-a") a = 1; if (n == 2 && prev == "slow-job b, parts part-b1 part-b2") b = 1; if (n == 3 && prev == "slow-job c, parts part-c") c = 1 }
  { prev = $0 }
  END { exit !(a && b && c) }
' "$dir/lane.out" || fail "the lines \"slow-time lane ...\" do not come right after \"slow-job a, parts part-a\", \"slow-job b, parts part-b1 part-b2\" and \"slow-job c, parts part-c\" ($dir/lane.out)"
grep -qE "^slow-time lane [0-9]+\\.[0-9] of $lane, longest part part-a " "$dir/lane.out" || fail "job a's sum names no longest part part-a ($dir/lane.out)"
grep -qE "^slow-time lane [0-9]+\\.[0-9] of $lane, longest part part-b[12] " "$dir/lane.out" || fail "job b's sum names no longest part of its own ($dir/lane.out)"
grep -qE "^slow-time lane [0-9]+\\.[0-9] of $lane, longest part part-c " "$dir/lane.out" || fail "job c's sum names no longest part part-c ($dir/lane.out)"

# 2. No SLOW_JOB: no slow-job line.
t alone > "$dir/alone.out" 2>&1 || fail "a lane of one job was refused ($dir/alone.out)"
! grep -q '^slow-job ' "$dir/alone.out" || fail "slow-time-sum without SLOW_JOB printed a line \"slow-job ...\" ($dir/alone.out)"
grep -q '^slow-time lane ' "$dir/alone.out" || fail "a lane of one job printed no line \"slow-time lane ...\" ($dir/alone.out)"

# 3. Job b over the part bound after job a passed.
if t lane SLOW_PART_BUDGET=0.5 B1_SECS=1 > "$dir/over.out" 2>&1; then
  fail "a lane whose job b ran part-b1 over SLOW_PART_BUDGET=0.5 exited 0 ($dir/over.out)"
fi
grep -q '^slow-job a, parts part-a$' "$dir/over.out" || fail "job a printed no line of its own before job b failed ($dir/over.out)"
grep -qE '^slow-time: the part part-b1 ran [0-9]+\.[0-9] s, over the bound of 0.5 s for a part$' "$dir/over.out" ||
  fail "job b's refusal did not name part-b1 ($dir/over.out)"
! grep -q '^slow-time: the part part-a ' "$dir/over.out" || fail "job a's part was refused at 0.5 s; the planted part-a ran over it, the case does not show job b's own sum ($dir/over.out)"
! grep -q '^slow-job c, ' "$dir/over.out" || fail "job c ran after job b failed ($dir/over.out)"

echo "$name: ok"
