#!/bin/sh
# Planted defects of the clock check of the gate's test steps (tests/gate/fixtures/clock.awk, which
# tests/gate/check-takes-no-nextest-list-inside-the-clock.sh runs on the tree; story
# the-gate-test-steps-end-within-their-budget-on-a-loaded-node, cut 1): inside the clock only
# the cargo calls of the timed steps are allowed (cargo nextest run, cargo test --workspace
# --locked --doc, cargo run --locked --manifest-path conformance/ess/Cargo.toml), so a list or
# a build in any other form is refused, also one through a variable.
# Each planted copy of Taskfile.yml adds one command to the step test, after the line
# "        vars:" that follows its line "      - task: test-split-check", and the check runs on
# "task --dry --verbose check" of that copy (no test runs and nothing is built). Each of the
# five forms must be refused, naming the planted line:
#   control      cargo nextest list --message-format oneline -p swell
#   no-dashes    cargo nextest list -p swell --message-format oneline
#   variable     c=cargo; $c nextest list --message-format oneline -p swell
#   no-run       cargo test --no-run --locked -p swell
#   build        cargo build --locked -p swell
# and a sixth line that only names cargo in a message (echo "...") must pass.
# Run from the repository root: sh tests/gate/check-refuses-a-cargo-call-of-another-form-inside-the-clock.sh
unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE CARGO_TARGET_DIR
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=check-refuses-a-cargo-call-of-another-form-inside-the-clock
dir=.out/gate-tests/$name
rm -rf "$dir"
mkdir -p "$dir" || { echo "$name: FAIL cannot make $dir"; exit 1; }

fail() {
  echo "$name: FAIL $*"
  exit 1
}

[ -f Taskfile.yml ] && [ -d taskfiles ] || fail "run it from the repository root"
[ -f tests/gate/fixtures/clock.awk ] || fail "no tests/gate/fixtures/clock.awk"

# form <id> <line> <refused|passes>: plant the line in a copy and run the check on its dry run.
form() {
  id=$1
  line=$2
  want=$3
  run=$dir/$id
  mkdir -p "$run/spec" "$run/conformance/test262" || fail "cannot make $run"
  cp -R taskfiles "$run/taskfiles" || fail "cannot copy taskfiles"
  cp spec/ess-inputs.yaml "$run/spec/" && cp conformance/test262/PIN "$run/conformance/test262/" || fail "cannot copy the files the task files read"
  LC_ALL=C awk -v add="      - $line" '
    /^  [a-z0-9-]+:$/ { intest = ($0 == "  test:") }
    { print }
    after { if ($0 ~ /^        vars:/) { print add; moved++ } after = 0 }
    intest && $0 == "      - task: test-split-check" { after = 1 }
    END { exit moved != 1 }
  ' Taskfile.yml > "$run/Taskfile.yml" || fail "cannot plant $id: the step test has no line \"      - task: test-split-check\" with its vars"
  task -d "$run" --dry --verbose check > "$run/dry.out" 2>&1 || fail "$id: task --dry --verbose check exited non-zero ($run/dry.out)"
  if why=$(LC_ALL=C awk -f tests/gate/fixtures/clock.awk "$run/dry.out"); then
    [ "$want" = passes ] || fail "$id: the clock check passed \"$line\" inside the clock ($run/dry.out)"
    echo "$name: $id: passes"
    return
  fi
  [ "$want" = refused ] || fail "$id: the clock check refused a line that only names cargo in a message: $why ($run/dry.out)"
  case "$why" in *"after gate-time-start that are not the forms of the timed steps"*"the first: $line") ;; *) fail "$id: the clock check refused, but not naming the planted line: $why" ;; esac
  echo "$name: $id: refused"
}

form control 'cargo nextest list --message-format oneline -p swell > /dev/null' refused
form no-dashes 'cargo nextest list -p swell --message-format oneline > /dev/null' refused
form variable 'c=cargo; $c nextest list --message-format oneline -p swell > /dev/null' refused
form no-run 'cargo test --no-run --locked -p swell > /dev/null' refused
form build 'cargo build --locked -p swell > /dev/null' refused
form message 'echo "a message that names cargo build and cargo nextest list"' passes
echo "$name: ok"
