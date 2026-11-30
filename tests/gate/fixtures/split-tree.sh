# The planted tree of tests/gate/test-runs-each-test-once-at-one-opt-level.sh and
# tests/gate/test-refuses-a-list-of-another-binary.sh: a stub cargo and a workspace of five
# tests of two binaries and an ignored one, whose lists and runs the step test reads (that
# script's header says what the stub answers). Not a script of gate-selftest: it lives outside
# tests/gate/*.sh. A script sources it from the repository root with "dir" (its work directory)
# and "root" (the repository root) set and a function "fail", then calls split_tree, which
# writes $dir/bin/cargo and $dir/bin/oneline-json.awk and plants $dir/run ("run" is set).
split_tree() {
  printf '%s\n' '#!/bin/sh' \
    'profile=test; prev=""; cfg=""; fmt=""' \
    'for a in "$@"; do' \
    '  [ "$prev" = "--cargo-profile" ] && profile=$a' \
    '  [ "$prev" = "--config-file" ] && cfg=$a' \
    '  [ "$prev" = "--message-format" ] && fmt=$a' \
    '  prev=$a' \
    'done' \
    'case " $* " in *" --workspace "*) target=workspace ;; *) target=packages ;; esac' \
    'kind=none; names=""; pkgs=""; pairs=""' \
    'if [ -n "$cfg" ]; then' \
    '  if grep -q "^default-filter = .not (" "$cfg"; then kind=not; else kind=only; fi' \
    '  line=$(grep "^default-filter = " "$cfg")' \
    '  names=$(printf "%s\n" "$line" | sed "s/binary_id(=[^)]*) & test(=[^)]*)//g" | grep -o "test(=[^)]*)" | sed "s/^test(=//; s/)\$//" | tr "\n" " ")' \
    '  pkgs=$(printf "%s\n" "$line" | grep -o "package(=[^)]*)" | sed "s/^package(=//; s/)\$//" | tr "\n" " ")' \
    '  pairs=$(printf "%s\n" "$line" | grep -o "binary_id(=[^)]*) & test(=[^)]*)" | sed "s/^binary_id(=//; s/) & test(=/ /; s/)\$//" | tr "\n" "|")' \
    'fi' \
    'all="swell::main deep::on_any_stack|swell::main deep::on_the_promised_stack|swell::main plain::outside_the_stack|swell::main realm_padding::the_profile_keeps_debug_assertions_and_overflow_checks_on"' \
    'ign="swell::main deep::ignored_without_a_feature"' \
    'extra=$(sed -n "s/^  TEST_OPT0_TESTS: //p" Taskfile.yml | tr " " "\n" | paste -d " " - - | tr "\n" "|")' \
    'if [ "$2" = list ] && [ "$fmt" = json-pretty ] && [ -z "$cfg" ]; then' \
    '  printf "{\n  \"test-count\": %s,\n  \"rust-suites\": {\n" "$(printf "%s\n" "$ign|$all|$extra" | tr "|" "\n" | grep -c " ")"' \
    '  printf "%s\n" "$ign|$all|$extra" | tr "|" "\n" | while read -r bin test; do' \
    '    [ -n "$bin" ] || continue' \
    '    if [ "$bin" != "${last:-}" ]; then b=$(printf "%s" "$bin" | tr ":" "_"); mkdir -p target/stub-bins; [ -e "target/stub-bins/$b" ] || : > "target/stub-bins/$b"; printf "    \"%s\": {\n      \"binary-id\": \"%s\",\n      \"binary-path\": \"%s/target/stub-bins/%s\",\n      \"testcases\": {\n" "$bin" "$bin" "$(pwd)" "$b"; fi' \
    '    last=$bin' \
    '    if [ "$bin $test" = "$ign" ]; then ig=true; st=mismatch; else ig=false; st=matches; fi' \
    '    printf "        \"%s\": {\n          \"kind\": \"test\",\n          \"ignored\": %s,\n          \"filter-match\": {\n            \"status\": \"%s\"\n          }\n        },\n" "$test" "$ig" "$st"' \
    '  done' \
    '  exit 0' \
    'fi' \
    'if [ "$2" = list ]; then' \
    '  if [ "${STUB_LIST_COMPILE:-}" = 1 ] && [ "$profile" = collect ]; then echo "   Compiling swell v0.1.0 (/src/crates/swell)" >&2; fi' \
    '  printf "%s\n" "$all|$extra" | tr "|" "\n" | while read -r bin test; do' \
    '    [ -n "$bin" ] || continue' \
    '    if [ "$bin" = swell::main ]; then' \
    '      case " $names " in *" $test "*) named=yes ;; *) named=no ;; esac' \
    '    else' \
    '      case " $pkgs " in *" ${bin%%::*} "*) named=yes ;; *) named=no ;; esac' \
    '      case "|$pairs" in *"|$bin $test|"*) named=no ;; esac' \
    '    fi' \
    '    case $kind in' \
    '      none) echo "$bin $test" ;;' \
    '      only) if [ "$named" = yes ]; then [ "${STUB_DEFECT:-}" = 1 ] && [ "$test" = plain::outside_the_stack ] || echo "$bin $test"; fi' \
    '            [ "${STUB_DEFECT:-}" = 1 ] && [ "$test" = deep::on_the_promised_stack ] && echo "$bin $test" ;;' \
    '      not) [ "$named" = yes ] || echo "$bin $test" ;;' \
    '    esac' \
    '  done | if [ "$fmt" = json-pretty ]; then mkdir -p target/stub-bins && awk -v bindir="$(pwd)/target/stub-bins" -f "$(dirname "$0")/oneline-json.awk"; else cat; fi' \
    '  exit 0' \
    'fi' \
    'printf "run profile %s target %s guard %s config-%s %s\n" "$profile" "$target" "${SWELL_NO_STACK_TESTS:-unset}" "$kind" "$names" >> "$STUB_LOG"' \
    'n=$("$0" nextest list --message-format oneline --config-file "$cfg" 2>/dev/null | grep -c " ")' \
    'mkdir -p target/nextest/default' \
    'if [ "$profile" = collect ]; then' \
    '  printf "<testsuites><testsuite><testcase name=\"deep::on_any_stack\" classname=\"swell::main\" time=\"0.300\"/></testsuite></testsuites>\n" > target/nextest/default/junit.xml' \
    '  echo "    Starting $n tests across 1 binary"' \
    '  if [ "${STUB_OPT1:-}" = fail ]; then echo "     Summary [   0.300s] $n tests run: $((n - 1)) passed, 1 failed, 0 skipped"; exit 100; fi' \
    '  echo "     Summary [   0.300s] $n tests run: $n passed, 0 skipped"' \
    'else' \
    '  printf "<testsuites><testsuite><testcase name=\"deep::on_the_promised_stack\" classname=\"swell::main\" time=\"0.200\"/><testcase name=\"run::at_the_nesting_limit\" classname=\"swell-test262::main\" time=\"0.100\"/></testsuite></testsuites>\n" > target/nextest/default/junit.xml' \
    '  echo "    Starting $n tests across 2 binaries"' \
    '  echo "     Summary [   0.200s] $n tests run: $n passed, 0 skipped"' \
    'fi' \
    'exit 0' > "$dir/bin/cargo" || fail "cannot write the stub cargo"
  chmod +x "$dir/bin/cargo"
  cp tests/gate/fixtures/oneline-json.awk "$dir/bin/" || fail "cannot copy tests/gate/fixtures/oneline-json.awk"

  run="$dir/run"
  mkdir -p "$run/crates/swell/tests/support" "$run/crates/swell/src" "$run/.out" "$run/.config" || fail "cannot make $run"
  pair='swell-test262::main run::at_the_nesting_limit'
  grep -q '^  TEST_OPT0_TESTS: ' Taskfile.yml || fail "Taskfile.yml has no line \"  TEST_OPT0_TESTS: <pairs>\" to plant the pair $pair in"
  sed "s/^  TEST_OPT0_TESTS: .*\$/  TEST_OPT0_TESTS: $pair/" Taskfile.yml > "$run/Taskfile.yml" || fail "cannot copy Taskfile.yml"
  grep -qxF "  TEST_OPT0_TESTS: $pair" "$run/Taskfile.yml" || fail "the planted Taskfile.yml does not hold the pair $pair"
  cp -R "$root/taskfiles" "$run/taskfiles" || fail "cannot copy taskfiles"
  cp "$root/.config/nextest.toml" "$run/.config/" || fail "cannot copy .config/nextest.toml"
  # Files the task files read when they load (taskfiles/spec.yml, taskfiles/test262*.yml).
  mkdir -p "$run/spec" "$run/conformance/test262" || fail "cannot make $run/spec"
  cp "$root/spec/ess-inputs.yaml" "$run/spec/" || fail "cannot copy spec/ess-inputs.yaml"
  cp "$root/conformance/test262/PIN" "$run/conformance/test262/" || fail "cannot copy conformance/test262/PIN"
  printf '[package]\nname = "swell"\n' > "$run/crates/swell/Cargo.toml"
  printf 'mod deep;\nmod plain;\nmod realm_padding;\nmod support;\n' > "$run/crates/swell/tests/main.rs"
  printf 'pub fn stack_with_room(bytes: usize) -> usize {\n    bytes / 8 * 7\n}\n' > "$run/crates/swell/tests/support/host.rs"
  printf '%s\n' \
    '#[test]' \
    'fn on_the_promised_stack() {' \
    '    let _ = stack_with_room(1 << 20);' \
    '}' \
    '' \
    '#[test]' \
    'fn on_any_stack() {' \
    '    assert_eq!(1 + 1, 2);' \
    '}' > "$run/crates/swell/tests/deep.rs"
  printf '#[test]\nfn outside_the_stack() {\n    assert_eq!(2 + 2, 4);\n}\n' > "$run/crates/swell/tests/plain.rs"
  printf '#[test]\nfn the_profile_keeps_debug_assertions_and_overflow_checks_on() {\n    assert!(cfg!(debug_assertions));\n}\n' > "$run/crates/swell/tests/realm_padding.rs"
}
