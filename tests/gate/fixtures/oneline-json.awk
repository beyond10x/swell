# The JSON of a stub's "cargo nextest list --message-format json-pretty" from its oneline
# list, for the planted scripts of tests/gate/ whose stub cargo writes the lists of the step
# test itself. Not a script of gate-selftest: it lives outside tests/gate/*.sh.
#
# Usage: <oneline list> | awk -v bindir=<dir> [-v universe=<file>] -f oneline-json.awk
#
# Reads lines "<binary-id> <test>", the tests that match, and prints the form task test-split
# reads: each test with the status "matches", or, with a universe (a file of lines
# "<binary-id> <test>", the tests the list considers), every test of the universe, "matches"
# when the input names it and "mismatch" otherwise, as cargo nextest list names a binary
# whose tests a filter leaves out. "test-count" is the number of tests printed; each binary
# is printed once per run of its lines, with "binary-path" <bindir>/<binary-id with each ":"
# as "_">. It makes an empty file at a binary's path when none is there and leaves one that
# is there as it is, so a list is never older than the binaries it names unless a script
# touches one after it. Lines of another form are left out.
BEGIN {
  if (universe != "") while ((getline line < universe) > 0) { if (split(line, f, " ") == 2) { n++; b[n] = f[1]; t[n] = f[2] } }
  use = (universe != "")
}
NF == 2 { if (use) hit[$1 " " $2] = 1; else { n++; b[n] = $1; t[n] = $2 } }
END {
  printf "{\n  \"test-count\": %d,\n  \"rust-suites\": {\n", n
  last = ""
  for (i = 1; i <= n; i++) {
    if (b[i] != last) {
      if (last != "") printf "      }\n    },\n"
      path = b[i]; gsub(/:/, "_", path); path = bindir "/" path
      printf "" >> path
      close(path)
      printf "    \"%s\": {\n      \"binary-id\": \"%s\",\n      \"binary-path\": \"%s\",\n      \"testcases\": {\n", b[i], b[i], path
      last = b[i]
    }
    st = (!use || ((b[i] " " t[i]) in hit)) ? "matches" : "mismatch"
    printf "        \"%s\": {\n          \"kind\": \"test\",\n          \"ignored\": false,\n          \"filter-match\": {\n            \"status\": \"%s\"\n          }\n        },\n", t[i], st
  }
  if (last != "") printf "      }\n    }\n"
  printf "  }\n}\n"
}
