# The clock check of the gate's test steps, read by the planted scripts
# tests/gate/check-takes-no-nextest-list-inside-the-clock.sh and
# tests/gate/check-refuses-a-cargo-call-of-another-form-inside-the-clock.sh. Not a script of
# gate-selftest: it lives outside tests/gate/*.sh.
#
# Usage: awk -f clock.awk <the output of "task --dry --verbose check">
#
# go-task prints 'task: "<name>" started' for each task it starts and each command, and runs
# none. The clock runs from the task gate-time-start to the task gate-time-sum. Before it, a
# command "cargo nextest list --..." must be printed: build-tests takes the lists of the step
# test there (task test-split). Inside it a cargo call is allowed only in the forms the timed
# steps use:
#   cargo nextest run ...                                      (not with --no-run, a build)
#   cargo test --workspace --locked --doc                      (test-doc)
#   cargo run --locked --manifest-path conformance/ess/Cargo.toml   (conform-engine)
# Each command line is read with its quoted text left out ("...", then '...'): a message that
# names cargo is not a call. The rest is split into words at blanks and at ; & | ( ) =. A word
# cargo whose next words are not one of those forms is refused, and so is a word nextest that
# does not follow the word cargo (a call through a variable, "$c nextest list ...").
# Exit 0, or 1 with one line that says why.
function strip(s) {
  gsub(/"([^"\\]|\\.)*"/, "", s)
  gsub(/'[^']*'/, "", s)
  return s
}
function refuse(line) {
  refused++
  if (first == "") first = line
}
/^task: "gate-time-start" started/ { start = 1; inside = 1; next }
/^task: "gate-time-sum" started/ { inside = 0; next }
{
  line = $0
  sub(/^task: \[[^]]*\] /, "", line)
  if (!inside) {
    if (!start && line ~ /cargo nextest list --/) before++
    next
  }
  s = strip(line)
  n = split(s, w, /[ \t;&|()=]+/)
  for (i = 1; i <= n; i++) {
    if (w[i] == "cargo") {
      if (w[i + 1] == "nextest" && w[i + 2] == "run" && s !~ /(^|[ \t])--no-run([ \t]|$)/) { i += 2; continue }
      if (w[i + 1] == "test" && w[i + 2] == "--workspace" && w[i + 3] == "--locked" && w[i + 4] == "--doc") { i += 4; continue }
      if (w[i + 1] == "run" && w[i + 2] == "--locked" && w[i + 3] == "--manifest-path" && w[i + 4] == "conformance/ess/Cargo.toml") { i += 4; continue }
      refuse(line)
      continue
    }
    if (w[i] == "nextest" && (i == 1 || w[i - 1] != "cargo")) refuse(line)
  }
}
END {
  if (!start) { print "no task gate-time-start started"; exit 1 }
  if (!before) { print "no cargo nextest list before gate-time-start"; exit 1 }
  if (refused) {
    printf "%d cargo call(s) after gate-time-start that are not the forms of the timed steps (cargo nextest run, cargo test --workspace --locked --doc, cargo run --locked --manifest-path conformance/ess/Cargo.toml), the first: %s\n", refused, first
    exit 1
  }
}
