# The summed counts of one run of "cargo test --doc": reads its log and prints
# "<label>: <n> test suites: <p> passed, <f> failed, <i> ignored", from the "test result:"
# lines. Exits 1 when status (cargo's exit status) is not 0, a test failed or the log has no
# "test result:" line. Used by the gate's step test-doc and by the lane's slow-test-collect.
# Usage: awk -v status=<n> -v label=<label> -f taskfiles/doc-tests.awk <log>
/^test result: / {
  suites++
  for (i = 1; i < NF; i++) {
    count = $i
    gsub(/[^0-9]/, "", count)
    if ($(i + 1) ~ /^passed/) passed += count
    if ($(i + 1) ~ /^failed/) failed += count
    if ($(i + 1) ~ /^ignored/) ignored += count
  }
}
END {
  print label ": " suites+0 " test suites: " passed+0 " passed, " failed+0 " failed, " ignored+0 " ignored"
  if (status != 0 || failed > 0 || suites == 0) exit 1
}
