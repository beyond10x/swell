#!/bin/sh
# The task slow-jobs-check (taskfiles/forge.yml, taskfiles/slow-jobs.awk) holds that the jobs of
# .github/workflows/slow.yml run, together, each part of task slow exactly once: the lane runs as
# three jobs on the forge (the operator's choices of 2026-12-01, story
# the-lane-slow-fits-its-bound-on-the-slower-runner-with-seventeen-slices), and a part that no
# job runs is a check the forge never makes, with every job green. A part is a task that a task
# of task slow calls right before a call of gate-time with LABEL slow-time (the part's
# slow-time line). The task reads SLOW_WORKFLOW (default the committed file); here a copy
# under .out/gate-tests/<name>/.
#   0. the committed workflow passes and prints its line for three jobs,
#   1. a copy whose job that runs task slow-job-tests runs task slow-runner in its place (a task
#      that runs no part) is refused, naming the parts slow-tests and slow-test-collect "run by
#      no job", and not the parts slow-test262 and test-realm-sizes, which the other jobs still
#      run,
#   2. a copy without the job that runs task slow-job-test262 (its lines up to the next job) is
#      refused, naming the parts slow-test262, test-stack-profiles and slow-gate-selftest,
#   3. a copy without the job that runs task slow-job-realm-sizes is refused, naming the parts
#      slow-realm-sizes-build and test-realm-sizes, and not the part slow-tests.
# Run from the repository root: sh tests/gate/slow-jobs-check-refuses-a-part-in-neither-job.sh
# Works only under .out/gate-tests/<name>/; prints "<name>: ok" or "<name>: FAIL <why>".

# The same output from task on any machine: no colour, and no "::error" line that go-task adds
# under GITHUB_ACTIONS (gate-selftest-is-colour-proof.sh checks this).
unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=slow-jobs-check-refuses-a-part-in-neither-job
dir=.out/gate-tests/$name
fail() { echo "$name: FAIL $*"; exit 1; }

rm -rf "$dir" && mkdir -p "$dir" || fail "cannot make $dir"
committed=.github/workflows/slow.yml
slow=$dir/slow.yml

# job_of <file> <run line>: the id of the job (a key two columns in under jobs:) that holds the
# line "run: <run line>".
job_of() {
  awk -v want="run: $2" '
    /^jobs:$/ { j = 1; next }
    j && /^[^ ]/ { j = 0 }
    j && /^  [A-Za-z0-9_-]+:$/ { id = $1; sub(/:$/, "", id) }
    j { t = $0; sub(/^ +/, "", t); if (t == want) { print id; exit } }
  ' "$1"
}

# drop <file> <job id>: the file without the lines of that job, up to the next job.
drop() {
  awk -v id="$2" '
    /^jobs:$/ { j = 1; print; next }
    /^[^ ]/ { j = 0; skip = 0 }
    j && /^  [A-Za-z0-9_-]+:$/ { skip = ($1 == id ":") }
    !skip { print }
  ' "$1"
}

# 0. The committed workflow.
task -d . slow-jobs-check > "$dir/committed.out" 2>&1 ||
  fail "slow-jobs-check refused the committed $committed ($dir/committed.out)"
grep -q "^slow-jobs-check: the 3 job(s) of $committed run the [1-9][0-9]* part(s) of task slow once each: " "$dir/committed.out" ||
  fail "slow-jobs-check printed no line \"the 3 job(s) of $committed run the <n> part(s) of task slow once each: ...\" ($dir/committed.out)"
tests_job=$(job_of "$committed" "task slow-job-tests")
[ -n "$tests_job" ] || fail "no job of $committed runs task slow-job-tests; the planted copies below would not differ"
t262_job=$(job_of "$committed" "task slow-job-test262")
[ -n "$t262_job" ] || fail "no job of $committed runs task slow-job-test262; the planted copies below would not differ"
realm_job=$(job_of "$committed" "task slow-job-realm-sizes")
[ -n "$realm_job" ] || fail "no job of $committed runs task slow-job-realm-sizes; the planted copies below would not differ"

# 1. The job of slow-job-tests runs slow-runner, which runs no part.
sed 's/^\( *run: task \)slow-job-tests$/\1slow-runner/' "$committed" > "$slow" || fail "cannot plant the run"
cmp -s "$slow" "$committed" && fail "the copy of $committed is the committed file"
if task -d . slow-jobs-check SLOW_WORKFLOW="$slow" > "$dir/runner.out" 2>&1; then
  fail "slow-jobs-check exited 0 with the job $tests_job running task slow-runner ($dir/runner.out)"
fi
for part in slow-tests slow-test-collect; do
  grep -qxF "slow-jobs-check: $slow: the part $part of task slow is run by no job" "$dir/runner.out" ||
    fail "slow-jobs-check did not name the part $part as run by no job ($dir/runner.out)"
done
for part in slow-test262 test-realm-sizes; do
  ! grep -q "the part $part " "$dir/runner.out" ||
    fail "slow-jobs-check named the part $part, which another job still runs ($dir/runner.out)"
done

# 2. No job of slow-job-test262.
drop "$committed" "$t262_job" > "$slow" || fail "cannot plant the missing job"
cmp -s "$slow" "$committed" && fail "the copy of $committed is the committed file: it has no job $t262_job to drop"
if task -d . slow-jobs-check SLOW_WORKFLOW="$slow" > "$dir/missing.out" 2>&1; then
  fail "slow-jobs-check exited 0 with $slow lacking the job $t262_job ($dir/missing.out)"
fi
for part in slow-test262 test-stack-profiles slow-gate-selftest; do
  grep -qxF "slow-jobs-check: $slow: the part $part of task slow is run by no job" "$dir/missing.out" ||
    fail "slow-jobs-check did not name the part $part as run by no job ($dir/missing.out)"
done

# 3. No job of slow-job-realm-sizes.
drop "$committed" "$realm_job" > "$slow" || fail "cannot plant the missing job"
cmp -s "$slow" "$committed" && fail "the copy of $committed is the committed file: it has no job $realm_job to drop"
if task -d . slow-jobs-check SLOW_WORKFLOW="$slow" > "$dir/realm.out" 2>&1; then
  fail "slow-jobs-check exited 0 with $slow lacking the job $realm_job ($dir/realm.out)"
fi
for part in slow-realm-sizes-build test-realm-sizes; do
  grep -qxF "slow-jobs-check: $slow: the part $part of task slow is run by no job" "$dir/realm.out" ||
    fail "slow-jobs-check did not name the part $part as run by no job ($dir/realm.out)"
done
! grep -q "the part slow-tests " "$dir/realm.out" ||
  fail "slow-jobs-check named the part slow-tests, which the job $tests_job still runs ($dir/realm.out)"

echo "$name: ok"
