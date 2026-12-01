#!/bin/sh
# The task workflow-tools-check (taskfiles/forge.yml) holds that every step of
# .github/workflows/check.yml whose name starts with "Install " is a step of each job of
# .github/workflows/slow.yml with the same name, env and run: the lane slow runs planted scripts
# that call the tools the gate installs, and a tool the lane's workflow does not install fails
# there on the forge only (the lane was red on the forge for want of ess, green on the build
# node, where ess is installed). The lane runs as three jobs (the operator's choices of
# 2026-12-01), each on a runner of its own, so each job installs every tool. The task reads the
# two files named by CHECK_WORKFLOW and SLOW_WORKFLOW (defaults: the committed files); here they
# are copies under .out/gate-tests/<name>/.
#   0. the committed pair passes and prints its line for the three jobs,
#   1. a copy of slow.yml without the step "Install ess" in any job is refused, naming the step
#      for each job,
#   2. a copy of slow.yml whose ESS_VERSION differs is refused, naming the step, its job and its
#      env,
#   3. a copy of slow.yml whose ess step runs another command is refused, naming the step, its
#      job and its run,
#   4. for the second job and for the third: a copy of slow.yml whose job lacks the step
#      "Install ess" (the others keep it) is refused, naming that job alone and the step.
# Run from the repository root: sh tests/gate/workflow-tools-check-refuses-a-lane-without-a-tool-of-the-gate.sh
# Works only under .out/gate-tests/<name>/; prints "<name>: ok" or "<name>: FAIL <why>".

# The same output from task on any machine: no colour, and no "::error" line that go-task adds
# under GITHUB_ACTIONS (gate-selftest-is-colour-proof.sh checks this).
unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=workflow-tools-check-refuses-a-lane-without-a-tool-of-the-gate
dir=.out/gate-tests/$name
fail() { echo "$name: FAIL $*"; exit 1; }

rm -rf "$dir" && mkdir -p "$dir" || fail "cannot make $dir"
check=$dir/check.yml
slow=$dir/slow.yml
cp .github/workflows/check.yml "$check" || fail "cannot copy check.yml"
jobs=$(awk '
  /^jobs:$/ { j = 1; next }
  j && /^[^ ]/ { j = 0 }
  j && /^  [A-Za-z0-9_-]+:$/ { id = $1; sub(/:$/, "", id); print id }
' .github/workflows/slow.yml)
njobs=$(printf '%s\n' "$jobs" | grep -c .)

# 0. The committed pair.
task -d . workflow-tools-check > "$dir/committed.out" 2>&1 ||
  fail "workflow-tools-check refused the committed workflows ($dir/committed.out)"
grep -q "^workflow-tools-check: [1-9][0-9]* install step(s) of .github/workflows/check.yml are in each of the $njobs job(s) of .github/workflows/slow.yml with the same name, env and run\$" "$dir/committed.out" ||
  fail "workflow-tools-check printed no line for the $njobs job(s) of the committed workflows ($dir/committed.out)"
grep -q 'name: Install ess$' .github/workflows/check.yml ||
  fail "check.yml has no step Install ess; the planted copies below would not differ"
[ "$njobs" = 3 ] || fail ".github/workflows/slow.yml has $njobs job(s), not the three of the lane (test262, the tests, the realm sizes)"

# 1. slow.yml without the step Install ess: its lines up to the next step are dropped in each job.
awk '
  /^      - name: Install ess$/ { skip = 1; next }
  skip && (/^      - / || /^  [^ ]/ || /^[^ ]/) { skip = 0 }
  !skip { print }
' .github/workflows/slow.yml > "$slow" || fail "cannot plant the missing step"
cmp -s "$slow" .github/workflows/slow.yml && fail "the copy of slow.yml is the committed file: it has no step Install ess to drop"
if task -d . workflow-tools-check CHECK_WORKFLOW="$check" SLOW_WORKFLOW="$slow" > "$dir/missing.out" 2>&1; then
  fail "workflow-tools-check exited 0 with $slow lacking the step Install ess ($dir/missing.out)"
fi
for job in $jobs; do
  grep -qE "^workflow-tools-check: $slow: the job $job lacks the step \"Install ess\" that $check:[0-9]+ has\$" "$dir/missing.out" ||
    fail "workflow-tools-check did not name the step Install ess, the job $job and the file $slow ($dir/missing.out)"
done

# 2. slow.yml with another ESS_VERSION.
sed 's/^\( *ESS_VERSION: \).*$/\1"0.0.1"/' .github/workflows/slow.yml > "$slow" || fail "cannot plant the version"
grep -q 'ESS_VERSION: "0.0.1"' "$slow" || fail "slow.yml has no ESS_VERSION to plant a version in"
if task -d . workflow-tools-check CHECK_WORKFLOW="$check" SLOW_WORKFLOW="$slow" > "$dir/version.out" 2>&1; then
  fail "workflow-tools-check exited 0 with $slow naming ESS_VERSION 0.0.1 ($dir/version.out)"
fi
grep -qE "^workflow-tools-check: $slow:[0-9]+: the step \"Install ess\" of the job [A-Za-z0-9_-]+ differs in env from $check:[0-9]+: " "$dir/version.out" ||
  fail "workflow-tools-check did not name the step Install ess, its job and its env ($dir/version.out)"

# 3. slow.yml whose ess step unpacks its archive another way (the only step with this line).
sed 's|^\( *\)tar -xzf "\$asset"$|\1tar -xzf "$asset" --strip-components=1|' .github/workflows/slow.yml > "$slow" ||
  fail "cannot plant the command"
grep -qF 'tar -xzf "$asset" --strip-components=1' "$slow" || fail "slow.yml has no ess step to plant a command in"
if task -d . workflow-tools-check CHECK_WORKFLOW="$check" SLOW_WORKFLOW="$slow" > "$dir/run.out" 2>&1; then
  fail "workflow-tools-check exited 0 with $slow running another command in Install ess ($dir/run.out)"
fi
grep -qE "^workflow-tools-check: $slow:[0-9]+: the step \"Install ess\" of the job [A-Za-z0-9_-]+ differs in run from $check:[0-9]+: " "$dir/run.out" ||
  fail "workflow-tools-check did not name the step Install ess, its job and its run ($dir/run.out)"

# 4. slow.yml whose second, then third, job lacks the step Install ess; the others keep it.
for k in 2 3; do
  job=$(printf '%s\n' "$jobs" | awk -v k="$k" 'NR == k')
  awk -v k="$k" '
    /^      - name: Install ess$/ { n++; if (n == k) { skip = 1; next } }
    skip && (/^      - / || /^  [^ ]/ || /^[^ ]/) { skip = 0 }
    !skip { print }
  ' .github/workflows/slow.yml > "$slow" || fail "cannot plant the missing step in the job $job"
  [ "$(grep -c '^      - name: Install ess$' "$slow")" = "$((njobs - 1))" ] ||
    fail "the copy of slow.yml does not lack the step Install ess in exactly one job ($slow)"
  if task -d . workflow-tools-check CHECK_WORKFLOW="$check" SLOW_WORKFLOW="$slow" > "$dir/job-$k.out" 2>&1; then
    fail "workflow-tools-check exited 0 with the job $job of $slow lacking the step Install ess ($dir/job-$k.out)"
  fi
  grep -qE "^workflow-tools-check: $slow: the job $job lacks the step \"Install ess\" that $check:[0-9]+ has\$" "$dir/job-$k.out" ||
    fail "workflow-tools-check did not name the step Install ess and the job $job ($dir/job-$k.out)"
  [ "$(grep -c 'lacks the step' "$dir/job-$k.out")" = 1 ] ||
    fail "workflow-tools-check named a job other than $job as lacking a step ($dir/job-$k.out)"
done

echo "$name: ok"
