#!/bin/sh
# The task slow-jobs-check (taskfiles/forge.yml, taskfiles/slow-jobs.awk) holds that the jobs of
# .github/workflows/slow.yml run, together, each part of task slow exactly once (the operator's
# choice of 2026-12-01, story the-lane-slow-fits-its-bound-on-the-slower-runner-with-seventeen-slices):
# a part that two jobs run costs the forge its seconds twice, and one job's clock holds a part
# whose bound the split was made for. The task reads SLOW_WORKFLOW (default the committed file);
# here a copy under .out/gate-tests/<name>/.
#   1. a copy whose job that runs task slow-job-test262 runs task slow-tests too is refused:
#      "the part slow-tests of task slow is run 2 times, by the job <test262 job> and the job
#      <tests job>",
#   2. a copy whose job that runs task slow-job-tests runs task slow-test-collect a second time
#      is refused: "the part slow-test-collect of task slow is run 2 times, by the job <tests
#      job> 2 times",
#   3. a copy with a fourth job, a copy of the job that runs task slow-job-test262 under another
#      id, is refused, naming the part slow-test262 and both jobs,
#   4. a part in two of the three jobs: a copy whose job that runs task slow-job-tests runs task
#      test-realm-sizes too (where the part ran before the lane was three jobs) is refused,
#      naming the part test-realm-sizes, the job of the tests and the job that runs task
#      slow-job-realm-sizes, and not the job of test262.
# Run from the repository root: sh tests/gate/slow-jobs-check-refuses-a-part-in-both-jobs.sh
# Works only under .out/gate-tests/<name>/; prints "<name>: ok" or "<name>: FAIL <why>".

# The same output from task on any machine: no colour, and no "::error" line that go-task adds
# under GITHUB_ACTIONS (gate-selftest-is-colour-proof.sh checks this).
unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=slow-jobs-check-refuses-a-part-in-both-jobs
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

task -d . slow-jobs-check > "$dir/committed.out" 2>&1 ||
  fail "slow-jobs-check refused the committed $committed ($dir/committed.out)"
tests_job=$(job_of "$committed" "task slow-job-tests")
[ -n "$tests_job" ] || fail "no job of $committed runs task slow-job-tests; the planted copies below would not differ"
t262_job=$(job_of "$committed" "task slow-job-test262")
[ -n "$t262_job" ] || fail "no job of $committed runs task slow-job-test262; the planted copies below would not differ"
realm_job=$(job_of "$committed" "task slow-job-realm-sizes")
[ -n "$realm_job" ] || fail "no job of $committed runs task slow-job-realm-sizes; the planted copies below would not differ"

# 1. slow-tests in both jobs.
sed 's/^\( *run: task slow-job-test262\)$/\1 slow-tests/' "$committed" > "$slow" || fail "cannot plant the run"
cmp -s "$slow" "$committed" && fail "the copy of $committed is the committed file"
if task -d . slow-jobs-check SLOW_WORKFLOW="$slow" > "$dir/both.out" 2>&1; then
  fail "slow-jobs-check exited 0 with slow-tests in the jobs $t262_job and $tests_job ($dir/both.out)"
fi
grep -qxF "slow-jobs-check: $slow: the part slow-tests of task slow is run 2 times, by the job $t262_job and the job $tests_job" "$dir/both.out" ||
  grep -qxF "slow-jobs-check: $slow: the part slow-tests of task slow is run 2 times, by the job $tests_job and the job $t262_job" "$dir/both.out" ||
  fail "slow-jobs-check did not name the part slow-tests and the jobs $t262_job and $tests_job ($dir/both.out)"

# 2. slow-test-collect twice in one job.
sed 's/^\( *run: task slow-job-tests\)$/\1 slow-test-collect/' "$committed" > "$slow" || fail "cannot plant the run"
cmp -s "$slow" "$committed" && fail "the copy of $committed is the committed file"
if task -d . slow-jobs-check SLOW_WORKFLOW="$slow" > "$dir/twice.out" 2>&1; then
  fail "slow-jobs-check exited 0 with slow-test-collect twice in the job $tests_job ($dir/twice.out)"
fi
grep -qxF "slow-jobs-check: $slow: the part slow-test-collect of task slow is run 2 times, by the job $tests_job 2 times" "$dir/twice.out" ||
  fail "slow-jobs-check did not name the part slow-test-collect run twice by the job $tests_job ($dir/twice.out)"

# 3. A fourth job, a copy of the job of slow-job-test262.
awk -v id="$t262_job" '
  /^[^ ]/ { j = ($0 == "jobs:"); keep = 0 }
  j && /^  [A-Za-z0-9_-]+:$/ { keep = ($1 == id ":") }
  { print }
  keep && !/^  [A-Za-z0-9_-]+:$/ { copy = copy $0 "\n" }
  END { printf "\n  %s-again:\n%s", id, copy }
' "$committed" > "$slow" || fail "cannot plant the third job"
grep -q "^  $t262_job-again:\$" "$slow" || fail "the planted copy has no job $t262_job-again ($slow)"
if task -d . slow-jobs-check SLOW_WORKFLOW="$slow" > "$dir/third.out" 2>&1; then
  fail "slow-jobs-check exited 0 with a fourth job $t262_job-again ($dir/third.out)"
fi
grep -qxF "slow-jobs-check: $slow: the part slow-test262 of task slow is run 2 times, by the job $t262_job and the job $t262_job-again" "$dir/third.out" ||
  fail "slow-jobs-check did not name the part slow-test262 and the jobs $t262_job and $t262_job-again ($dir/third.out)"

# 4. test-realm-sizes in two of the three jobs: the job of the tests runs it as before.
sed 's/^\( *run: task slow-job-tests\)$/\1 test-realm-sizes/' "$committed" > "$slow" || fail "cannot plant the run"
cmp -s "$slow" "$committed" && fail "the copy of $committed is the committed file"
if task -d . slow-jobs-check SLOW_WORKFLOW="$slow" > "$dir/two-of-three.out" 2>&1; then
  fail "slow-jobs-check exited 0 with test-realm-sizes in the jobs $tests_job and $realm_job ($dir/two-of-three.out)"
fi
grep -qxF "slow-jobs-check: $slow: the part test-realm-sizes of task slow is run 2 times, by the job $tests_job and the job $realm_job" "$dir/two-of-three.out" ||
  grep -qxF "slow-jobs-check: $slow: the part test-realm-sizes of task slow is run 2 times, by the job $realm_job and the job $tests_job" "$dir/two-of-three.out" ||
  fail "slow-jobs-check did not name the part test-realm-sizes and the jobs $tests_job and $realm_job ($dir/two-of-three.out)"
! grep -qF "the job $t262_job" "$dir/two-of-three.out" ||
  fail "slow-jobs-check named the job $t262_job, which does not run test-realm-sizes ($dir/two-of-three.out)"

echo "$name: ok"
