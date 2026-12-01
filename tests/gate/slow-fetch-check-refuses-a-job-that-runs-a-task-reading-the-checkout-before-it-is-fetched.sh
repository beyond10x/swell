#!/bin/sh
# The task slow-fetch-check (taskfiles/forge.yml, taskfiles/slow-jobs.awk with mode fetch, a step
# of forge-check) holds that each job of .github/workflows/slow.yml fetches the pinned test262
# checkout (task test262-fetch) before it runs a task that reads it: slow-test262 and
# gate-selftest (the planted scripts of tests/gate/, two of which read .cache/test262/<commit>).
# When the lane was one job, slow-test262 fetched the checkout before the planted scripts ran;
# when it became two jobs, the job of the tests never fetched it, and on the forge's runner,
# which has no checkout of its own, two planted scripts failed ("no pinned checkout at
# .cache/test262/<commit>", forge run 46609860831, the head cd55c76e), with the lane green here,
# where the tree has the checkout (story
# the-lane-slow-fits-its-bound-on-the-slower-runner-with-seventeen-slices). The lane is three
# jobs now, and the job of test262 runs the planted scripts after slow-test262. The task reads
# TASK_FILES (default Taskfile.yml taskfiles/*.yml), SLOW_WORKFLOW (default the committed file)
# and SLOW_NEEDS_TEST262 (the tasks that read the checkout); here copies under
# .out/gate-tests/<name>/.
#   0. the committed tree passes and prints its line for three jobs,
#   1. a copy of Taskfile.yml whose gate-selftest lacks its call of test262-fetch passes with the
#      committed workflow (the job of test262 fetched the checkout in slow-test262 before it), and
#      is refused with a copy of the workflow whose job of the realm sizes runs task
#      slow-gate-selftest in place of its own task, naming that job and the task gate-selftest,
#      and not the job of test262,
#   2. a copy of Taskfile.yml whose slow-test262 lacks its call of test262-fetch is refused,
#      naming the job of test262 and the task slow-test262, not the task gate-selftest of the
#      same job (it fetches first itself) and neither other job,
#   3. a copy of Taskfile.yml whose gate-selftest calls test262-fetch after a command of its own
#      is refused with the workflow of case 1: the call stands first, not somewhere in the task.
# Run from the repository root:
#   sh tests/gate/slow-fetch-check-refuses-a-job-that-runs-a-task-reading-the-checkout-before-it-is-fetched.sh
# Works only under .out/gate-tests/<name>/; prints "<name>: ok" or "<name>: FAIL <why>".

# The same output from task on any machine: no colour, and no "::error" line that go-task adds
# under GITHUB_ACTIONS (gate-selftest-is-colour-proof.sh checks this).
unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE SLOW_NEEDS_TEST262
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=slow-fetch-check-refuses-a-job-that-runs-a-task-reading-the-checkout-before-it-is-fetched
dir=.out/gate-tests/$name
fail() { echo "$name: FAIL $*"; exit 1; }

rm -rf "$dir" && mkdir -p "$dir" || fail "cannot make $dir"
committed=.github/workflows/slow.yml
taskfile=$dir/Taskfile.yml
selftest=$dir/slow.yml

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

# plant <file> <task>: a copy of the task file in $dir without the command
# "      - task: test262-fetch" of the task.
plant() {
  awk -v task="$2" '
    $0 == "  " task ":" { in_task = 1 }
    in_task && $0 != "  " task ":" && /^  [A-Za-z0-9_.:-]+:$/ { in_task = 0 }
    in_task && !done && $0 == "      - task: test262-fetch" { done = 1; next }
    { print }
    END { if (!done) exit 1 }
  ' "$1" > "$dir/${1##*/}"
}

# 0. The committed tree.
task -d . slow-fetch-check > "$dir/committed.out" 2>&1 ||
  fail "slow-fetch-check refused the committed tree ($dir/committed.out)"
grep -q "^slow-fetch-check: the 3 job(s) of $committed fetch the pinned test262 checkout (task test262-fetch) before each task that reads it: " "$dir/committed.out" ||
  fail "slow-fetch-check printed no line \"the 3 job(s) of $committed fetch the pinned test262 checkout (task test262-fetch) before each task that reads it: ...\" ($dir/committed.out)"
tests_job=$(job_of "$committed" "task slow-job-tests")
[ -n "$tests_job" ] || fail "no job of $committed runs task slow-job-tests; the planted copies below would not differ"
t262_job=$(job_of "$committed" "task slow-job-test262")
[ -n "$t262_job" ] || fail "no job of $committed runs task slow-job-test262; the planted copies below would not differ"
realm_job=$(job_of "$committed" "task slow-job-realm-sizes")
[ -n "$realm_job" ] || fail "no job of $committed runs task slow-job-realm-sizes; the planted copies below would not differ"
sed 's/^\( *run: task \)slow-job-realm-sizes$/\1slow-gate-selftest/' "$committed" > "$selftest" || fail "cannot plant the workflow"
cmp -s "$selftest" "$committed" && fail "the copy of $committed is the committed file: no job runs task slow-job-realm-sizes alone"

# 1. gate-selftest without its fetch.
plant Taskfile.yml gate-selftest || fail "gate-selftest has no command \"- task: test262-fetch\" under cmds:; the planted copy would not differ"
cmp -s "$taskfile" Taskfile.yml && fail "the copy of Taskfile.yml is the committed file: gate-selftest has no fetch to take out"
task -d . slow-fetch-check TASK_FILES="$taskfile taskfiles/*.yml" > "$dir/selftest-committed.out" 2>&1 ||
  fail "slow-fetch-check refused gate-selftest without its fetch in the committed workflow, where the job $t262_job fetches in slow-test262 before it ($dir/selftest-committed.out)"
if task -d . slow-fetch-check TASK_FILES="$taskfile taskfiles/*.yml" SLOW_WORKFLOW="$selftest" > "$dir/selftest.out" 2>&1; then
  fail "slow-fetch-check exited 0 with gate-selftest lacking its fetch in the job $realm_job ($dir/selftest.out)"
fi
grep -qF "slow-fetch-check: $selftest: the job $realm_job runs task gate-selftest, which reads the pinned test262 checkout, before any call of task test262-fetch" "$dir/selftest.out" ||
  fail "slow-fetch-check did not name the job $realm_job and the task gate-selftest ($dir/selftest.out)"
! grep -qF "the job $t262_job runs" "$dir/selftest.out" ||
  fail "slow-fetch-check named the job $t262_job, which fetches in slow-test262 before its planted scripts ($dir/selftest.out)"

# 2. slow-test262 without its fetch.
plant taskfiles/test262.yml slow-test262 || fail "slow-test262 has no command \"- task: test262-fetch\" under cmds:; the planted copy would not differ"
others=$(ls taskfiles/*.yml | grep -v "^taskfiles/test262\.yml\$" | tr "\n" " ")
if task -d . slow-fetch-check TASK_FILES="Taskfile.yml $dir/test262.yml $others" > "$dir/test262.out" 2>&1; then
  fail "slow-fetch-check exited 0 with slow-test262 lacking its fetch ($dir/test262.out)"
fi
grep -qF "slow-fetch-check: $committed: the job $t262_job runs task slow-test262, which reads the pinned test262 checkout, before any call of task test262-fetch" "$dir/test262.out" ||
  fail "slow-fetch-check did not name the job $t262_job and the task slow-test262 ($dir/test262.out)"
! grep -qF "runs task gate-selftest" "$dir/test262.out" ||
  fail "slow-fetch-check named the task gate-selftest, which fetches first itself ($dir/test262.out)"
for other in "$tests_job" "$realm_job"; do
  ! grep -qF "the job $other runs" "$dir/test262.out" ||
    fail "slow-fetch-check named the job $other, which runs no task that reads the checkout ($dir/test262.out)"
done

# 3. The fetch not first in gate-selftest.
awk '
  $0 == "  gate-selftest:" { in_task = 1 }
  in_task && /^  [A-Za-z0-9_.:-]+:$/ && $0 != "  gate-selftest:" { in_task = 0 }
  in_task && !done && $0 == "      - task: test262-fetch" { print "      - mkdir -p .out/gate-tests"; print; done = 1; next }
  in_task && done && !dropped && $0 == "      - mkdir -p .out/gate-tests" { dropped = 1; next }
  { print }
' Taskfile.yml > "$taskfile" || fail "cannot plant the late fetch"
cmp -s "$taskfile" Taskfile.yml && fail "the copy of Taskfile.yml is the committed file: gate-selftest has no first fetch to move"
if task -d . slow-fetch-check TASK_FILES="$taskfile taskfiles/*.yml" SLOW_WORKFLOW="$selftest" > "$dir/late.out" 2>&1; then
  fail "slow-fetch-check exited 0 with the fetch of gate-selftest after another command ($dir/late.out)"
fi
grep -qF "the job $realm_job runs task gate-selftest, which reads the pinned test262 checkout, before any call of task test262-fetch" "$dir/late.out" ||
  fail "slow-fetch-check did not name the job $realm_job and the task gate-selftest for a late fetch ($dir/late.out)"

echo "$name: ok"
