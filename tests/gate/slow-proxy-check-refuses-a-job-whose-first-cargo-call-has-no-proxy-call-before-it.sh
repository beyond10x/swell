#!/bin/sh
# The task slow-proxy-check (taskfiles/forge.yml, taskfiles/slow-jobs.awk with mode proxy, a
# step of forge-check) holds that each task a job of .github/workflows/slow.yml runs calls the
# toolchain's proxy alone ("rustc --version", slow-open's first command) before its first
# cargo call. rust-toolchain.toml names a component (llvm-tools) and a target
# (x86_64-unknown-none) that the toolchain step of the forge's job does not install; rustup's
# proxy installs them at the first cargo call. In the job of the tests the first cargo calls
# were the background builds of slow-collect-start and the foreground cargo of slow-tests,
# started within a second: two proxies downloaded the same component at once and the job
# failed 14 s after its start ("could not rename 'downloaded' file", forge run 46600822757,
# the head 9afbff1f), with the lane green here, where the toolchain is complete (story
# the-lane-slow-fits-its-bound-on-the-slower-runner-with-seventeen-slices). The task reads
# TASK_FILES (default Taskfile.yml taskfiles/*.yml) and SLOW_WORKFLOW (default the committed
# file); here copies under .out/gate-tests/<name>/.
#   0. the committed tree passes and prints its line,
#   1. a copy of Taskfile.yml whose slow-open lacks the proxy call is refused, naming the three
#      jobs, each with its first cargo call (in build-test262-runner for the job of test262, in
#      slow-collect-start for the job of the tests, in build-realm-sizes for the job of the
#      realm sizes) and the missing call,
#   2. a copy of the workflow whose job of test262 runs task build-test262-runner (a task
#      whose first command is a cargo call) in place of task slow-job-test262 is refused,
#      naming that task and neither other job,
#   3. a copy of Taskfile.yml with a cargo call planted before the proxy call in slow-open is
#      refused: the order, not the presence, is what is held.
# Run from the repository root:
#   sh tests/gate/slow-proxy-check-refuses-a-job-whose-first-cargo-call-has-no-proxy-call-before-it.sh
# Works only under .out/gate-tests/<name>/; prints "<name>: ok" or "<name>: FAIL <why>".

# The same output from task on any machine: no colour, and no "::error" line that go-task adds
# under GITHUB_ACTIONS (gate-selftest-is-colour-proof.sh checks this).
unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=slow-proxy-check-refuses-a-job-whose-first-cargo-call-has-no-proxy-call-before-it
dir=.out/gate-tests/$name
fail() { echo "$name: FAIL $*"; exit 1; }

rm -rf "$dir" && mkdir -p "$dir" || fail "cannot make $dir"
committed=.github/workflows/slow.yml
taskfile=$dir/Taskfile.yml
workflow=$dir/slow.yml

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

# 0. The committed tree.
task -d . slow-proxy-check > "$dir/committed.out" 2>&1 ||
  fail "slow-proxy-check refused the committed tree ($dir/committed.out)"
grep -q "^slow-proxy-check: the 3 job(s) of $committed call the toolchain's proxy (rustc --version) before their first cargo call: " "$dir/committed.out" ||
  fail "slow-proxy-check printed no line \"the 3 job(s) of $committed call the toolchain's proxy (rustc --version) before their first cargo call: ...\" ($dir/committed.out)"
tests_job=$(job_of "$committed" "task slow-job-tests")
[ -n "$tests_job" ] || fail "no job of $committed runs task slow-job-tests; the planted copies below would not differ"
t262_job=$(job_of "$committed" "task slow-job-test262")
[ -n "$t262_job" ] || fail "no job of $committed runs task slow-job-test262; the planted copies below would not differ"
realm_job=$(job_of "$committed" "task slow-job-realm-sizes")
[ -n "$realm_job" ] || fail "no job of $committed runs task slow-job-realm-sizes; the planted copies below would not differ"
grep -qxF '      - rustc --version' Taskfile.yml ||
  fail "Taskfile.yml has no command \"- rustc --version\" at the indent of a task's cmds; the planted copies below would not differ"

# 1. slow-open without the proxy call.
awk '
  /^  slow-open:$/ { in_open = 1 }
  /^  slow-job-test262:$/ { in_open = 0 }
  in_open && $0 == "      - rustc --version" { next }
  { print }
' Taskfile.yml > "$taskfile" || fail "cannot plant the missing call"
cmp -s "$taskfile" Taskfile.yml && fail "the copy of Taskfile.yml is the committed file: slow-open has no proxy call to take out"
if task -d . slow-proxy-check TASK_FILES="$taskfile taskfiles/*.yml" > "$dir/missing.out" 2>&1; then
  fail "slow-proxy-check exited 0 with slow-open lacking the proxy call ($dir/missing.out)"
fi
grep -qF "slow-proxy-check: $committed: the job $t262_job runs task slow-job-test262, whose first cargo call (task build-test262-runner:" "$dir/missing.out" ||
  fail "slow-proxy-check did not name the job $t262_job and its first cargo call in build-test262-runner ($dir/missing.out)"
grep -qF "slow-proxy-check: $committed: the job $tests_job runs task slow-job-tests, whose first cargo call (task slow-collect-start:" "$dir/missing.out" ||
  fail "slow-proxy-check did not name the job $tests_job and its first cargo call in slow-collect-start ($dir/missing.out)"
grep -qF "slow-proxy-check: $committed: the job $realm_job runs task slow-job-realm-sizes, whose first cargo call (task build-realm-sizes:" "$dir/missing.out" ||
  fail "slow-proxy-check did not name the job $realm_job and its first cargo call in build-realm-sizes ($dir/missing.out)"
grep -qF "comes before any call of the toolchain's proxy alone (rustc --version)" "$dir/missing.out" ||
  fail "slow-proxy-check did not name the missing proxy call ($dir/missing.out)"

# 2. A job that runs a task which starts with a cargo call.
sed 's/^\( *run: task \)slow-job-test262$/\1build-test262-runner/' "$committed" > "$workflow" || fail "cannot plant the run"
cmp -s "$workflow" "$committed" && fail "the copy of $committed is the committed file"
if task -d . slow-proxy-check SLOW_WORKFLOW="$workflow" > "$dir/run.out" 2>&1; then
  fail "slow-proxy-check exited 0 with the job $t262_job running task build-test262-runner ($dir/run.out)"
fi
grep -qF "slow-proxy-check: $workflow: the job $t262_job runs task build-test262-runner, whose first cargo call (task build-test262-runner:" "$dir/run.out" ||
  fail "slow-proxy-check did not name the job $t262_job running task build-test262-runner ($dir/run.out)"
for other in "$tests_job" "$realm_job"; do
  ! grep -qF "the job $other runs" "$dir/run.out" ||
    fail "slow-proxy-check named the job $other, which still opens with the proxy call ($dir/run.out)"
done

# 3. The proxy call after a cargo call: a cargo call planted as the first command of slow-open.
awk '
  /^  slow-open:$/ { in_open = 1 }
  /^  slow-job-test262:$/ { in_open = 0 }
  in_open && $0 == "      - rustc --version" { print "      - cargo metadata --locked --no-deps --format-version 1 > /dev/null" }
  { print }
' Taskfile.yml > "$taskfile" || fail "cannot plant the late call"
if task -d . slow-proxy-check TASK_FILES="$taskfile taskfiles/*.yml" > "$dir/late.out" 2>&1; then
  fail "slow-proxy-check exited 0 with a cargo call before the proxy call in slow-open ($dir/late.out)"
fi
grep -qF "whose first cargo call (task slow-open:" "$dir/late.out" ||
  fail "slow-proxy-check did not name slow-open as the task of the first cargo call ($dir/late.out)"

echo "$name: ok"
