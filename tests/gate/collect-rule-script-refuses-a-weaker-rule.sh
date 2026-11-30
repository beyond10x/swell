#!/bin/sh
# Planted defects of the rule of the gate's collect step against its planted script
# (taskfiles/collect-mode.yml, COLLECT_GATE_FILTER and COLLECT_GATE_COUNT, held by
# tests/gate/test-collect-runs-the-tests-of-its-rule.sh; story
# the-gate-test-steps-end-within-their-budget-on-a-loaded-node): a rule weaker than the
# repository's keeps fewer of that script's tests, and the script fails on it.
# For each value of the line COLLECT_GATE_FILTER, planted in a copy of the repository's
# Taskfile.yml, taskfiles/, tests/gate/fixtures/ and that script
# (.out/gate-tests/<name>/<id>/root), the script runs there and its exit and last line are read:
#   control          the repository's rule                                  exit 0
#   seven-names      test(/^tracing::|^heap::collect::tests::marks_roots$|a_value_survives_a_collection$/)
#                                                                           fails
#   no-heap-term     the rule without its term (binary_id(swell) & test(/^heap::/))   fails
#   only-collect     test(/^tracing::/) | test(/collect/)                   fails
#   tracing-typo     the rule with ^tracin_:: for ^tracing::                fails
#   unknown-binary   binary_id(swell::nope) | <the rule>                    fails (the stub refuses
#                    it as cargo-nextest does)
#   empty            ''                                                     fails
#   (blanks at the end of the line: case 9 of that script)
# Then, in the control's planted tree, a caller's value through the environment
# (COLLECT_GATE_FILTER='all()' task test-collect) is not taken: the step runs the rule's tests or
# refuses. Nothing is built; the stub cargo of tests/gate/fixtures runs.
# Run from the repository root: sh tests/gate/collect-rule-script-refuses-a-weaker-rule.sh
unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE CARGO_TARGET_DIR COLLECT_GATE_FILTER COLLECT_GATE_COUNT
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=collect-rule-script-refuses-a-weaker-rule
dir=.out/gate-tests/$name
rm -rf "$dir"
mkdir -p "$dir" || { echo "$name: FAIL cannot make $dir"; exit 1; }
top=$(pwd)
script=tests/gate/test-collect-runs-the-tests-of-its-rule.sh

fail() {
  echo "$name: FAIL $*"
  exit 1
}

[ -f "$script" ] && [ -f taskfiles/collect-mode.yml ] || fail "run it from the repository root"
orig=$(sed -n 's/^  COLLECT_GATE_FILTER: //p' taskfiles/collect-mode.yml)
[ -n "$orig" ] || fail "taskfiles/collect-mode.yml has no line COLLECT_GATE_FILTER"

# variant <id> <value> <ok|fails>
variant() {
  id=$1
  value=$2
  want=$3
  root=$dir/$id/root
  mkdir -p "$root/tests/gate" "$root/.config" "$root/spec" "$root/conformance/test262" || fail "cannot make $root"
  cp Taskfile.yml "$root/" && cp -R taskfiles "$root/" && cp -R tests/gate/fixtures "$root/tests/gate/" && cp "$script" "$root/tests/gate/" &&
    cp .config/nextest.toml "$root/.config/" && cp spec/ess-inputs.yaml "$root/spec/" && cp conformance/test262/PIN "$root/conformance/test262/" || fail "cannot copy the tree into $root"
  LC_ALL=C awk -v v="$value" '/^  COLLECT_GATE_FILTER: / { print "  COLLECT_GATE_FILTER: " v; n++; next } { print } END { exit n != 1 }' taskfiles/collect-mode.yml > "$root/taskfiles/collect-mode.yml" || fail "cannot plant $id"
  st=0
  (cd "$root" && sh "$script") > "$dir/$id/out" 2>&1 || st=$?
  last=$(tail -n 1 "$dir/$id/out")
  if [ "$want" = ok ]; then
    [ "$st" = 0 ] && [ "$last" = "test-collect-runs-the-tests-of-its-rule: ok" ] || fail "$id: the script failed on a rule it should pass: exit $st: $last"
  else
    [ "$st" != 0 ] || fail "$id: the script passed a weaker rule: $last"
    case "$last" in "test-collect-runs-the-tests-of-its-rule: FAIL "*) ;; *) fail "$id: the script did not say why it failed: $last" ;; esac
  fi
  echo "$name: $id: exit $st: $last"
}

variant control "$orig" ok
variant seven-names 'test(/^tracing::|^heap::collect::tests::marks_roots$|a_value_survives_a_collection$/)' fails
nh=$(printf '%s' "$orig" | sed 's/(binary_id(swell) & test(\/^heap::\/)) | //')
[ "$nh" != "$orig" ] || fail "the rule has no term (binary_id(swell) & test(/^heap::/)) to leave out"
variant no-heap-term "$nh" fails
variant only-collect 'test(/^tracing::/) | test(/collect/)' fails
ty=$(printf '%s' "$orig" | sed 's/\^tracing::/^tracin_::/')
[ "$ty" != "$orig" ] || fail "the rule has no term ^tracing:: to misspell"
variant tracing-typo "$ty" fails
variant unknown-binary "binary_id(swell::nope) | $orig" fails
variant empty "''" fails

# A caller's value through the environment, in the control's planted tree.
u=$dir/control/root/.out/gate-tests/test-collect-runs-the-tests-of-its-rule
[ -d "$u/run" ] || fail "the control left no planted tree $u/run"
: > "$dir/stub-env.log"
st=0
COLLECT_GATE_FILTER='all()' STUB_TESTS="$top/$u/run/stub-tests" STUB_LOG="$top/$dir/stub-env.log" PATH="$top/$u/bin:$PATH" task -d "$u/run" test-collect > "$dir/env.out" 2>&1 || st=$?
awk '/^run / { f = ($0 ~ / features=collect-every-safe-point /) } /^ran / && f { print $3, $4 }' "$dir/stub-env.log" | LC_ALL=C sort -u > "$dir/env-ran.txt"
if [ "$st" = 0 ]; then
  cmp -s "$u/kept.txt" "$dir/env-ran.txt" || fail "a caller's COLLECT_GATE_FILTER through the environment ran other tests than the rule's ($dir/env-ran.txt)"
else
  grep -qF 'test-collect: COLLECT_GATE_FILTER=all() is not the value ' "$dir/env.out" && [ ! -s "$dir/env-ran.txt" ] ||
    fail "a caller's COLLECT_GATE_FILTER through the environment failed without the refusal, or ran tests ($dir/env.out)"
fi
echo "$name: env: exit $st, $(grep -c . "$dir/env-ran.txt") test(s) ran"
echo "$name: ok"
