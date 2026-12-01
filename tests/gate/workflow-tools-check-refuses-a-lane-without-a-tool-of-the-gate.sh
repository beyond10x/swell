#!/bin/sh
# The task workflow-tools-check (taskfiles/forge.yml) holds that every step of
# .github/workflows/check.yml whose name starts with "Install " is a step of
# .github/workflows/slow.yml with the same name, env and run: the lane slow runs planted scripts
# that call the tools the gate installs, and a tool the lane's workflow does not install fails
# there on the forge only (the lane was red on the forge for want of ess, green on the build
# node, where ess is installed). The task reads the two files named by CHECK_WORKFLOW and
# SLOW_WORKFLOW (defaults: the committed files); here they are copies under .out/gate-tests/<name>/.
#   0. the committed pair passes and prints its line,
#   1. a copy of slow.yml without the step "Install ess" is refused, naming the step,
#   2. a copy of slow.yml whose ESS_VERSION differs is refused, naming the step and its env,
#   3. a copy of slow.yml whose ess step runs another command is refused, naming the step and
#      its run.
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

# 0. The committed pair.
task -d . workflow-tools-check > "$dir/committed.out" 2>&1 ||
  fail "workflow-tools-check refused the committed workflows ($dir/committed.out)"
grep -q '^workflow-tools-check: [1-9][0-9]* install step(s) of .github/workflows/check.yml are in .github/workflows/slow.yml with the same name, env and run$' "$dir/committed.out" ||
  fail "workflow-tools-check printed no line for the committed workflows ($dir/committed.out)"
grep -q 'name: Install ess$' .github/workflows/check.yml ||
  fail "check.yml has no step Install ess; the planted copies below would not differ"

# 1. slow.yml without the step Install ess: its lines up to the next step are dropped.
awk '
  /^      - name: Install ess$/ { skip = 1; next }
  skip && /^      - / { skip = 0 }
  !skip { print }
' .github/workflows/slow.yml > "$slow" || fail "cannot plant the missing step"
cmp -s "$slow" .github/workflows/slow.yml && fail "the copy of slow.yml is the committed file: it has no step Install ess to drop"
if task -d . workflow-tools-check CHECK_WORKFLOW="$check" SLOW_WORKFLOW="$slow" > "$dir/missing.out" 2>&1; then
  fail "workflow-tools-check exited 0 with $slow lacking the step Install ess ($dir/missing.out)"
fi
grep -qE "^workflow-tools-check: $slow: lacks the step \"Install ess\" that $check:[0-9]+ has\$" "$dir/missing.out" ||
  fail "workflow-tools-check did not name the step Install ess and the file $slow ($dir/missing.out)"

# 2. slow.yml with another ESS_VERSION.
sed 's/^\( *ESS_VERSION: \).*$/\1"0.0.1"/' .github/workflows/slow.yml > "$slow" || fail "cannot plant the version"
grep -q 'ESS_VERSION: "0.0.1"' "$slow" || fail "slow.yml has no ESS_VERSION to plant a version in"
if task -d . workflow-tools-check CHECK_WORKFLOW="$check" SLOW_WORKFLOW="$slow" > "$dir/version.out" 2>&1; then
  fail "workflow-tools-check exited 0 with $slow naming ESS_VERSION 0.0.1 ($dir/version.out)"
fi
grep -qE "^workflow-tools-check: $slow:[0-9]+: the step \"Install ess\" differs in env from $check:[0-9]+: " "$dir/version.out" ||
  fail "workflow-tools-check did not name the step Install ess and its env ($dir/version.out)"

# 3. slow.yml whose ess step unpacks its archive another way (the only step with this line).
sed 's|^\( *\)tar -xzf "\$asset"$|\1tar -xzf "$asset" --strip-components=1|' .github/workflows/slow.yml > "$slow" ||
  fail "cannot plant the command"
grep -qF 'tar -xzf "$asset" --strip-components=1' "$slow" || fail "slow.yml has no ess step to plant a command in"
if task -d . workflow-tools-check CHECK_WORKFLOW="$check" SLOW_WORKFLOW="$slow" > "$dir/run.out" 2>&1; then
  fail "workflow-tools-check exited 0 with $slow running another command in Install ess ($dir/run.out)"
fi
grep -qE "^workflow-tools-check: $slow:[0-9]+: the step \"Install ess\" differs in run from $check:[0-9]+: " "$dir/run.out" ||
  fail "workflow-tools-check did not name the step Install ess and its run ($dir/run.out)"

echo "$name: ok"
