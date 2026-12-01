#!/bin/sh
# The guard list of slice 17: the cases outside slice 17 under the directories of guard-dirs.txt
# whose every run passes in <runs>. A change that marks a call as a tail call and replaces a frame
# can break exactly these constructs (calls, tagged templates, return, try and finally, the loops
# and their iterator closing, generators and async functions, constructors and super calls, direct
# eval, arrow functions, Function.prototype.call and apply, Reflect.apply, Proxy apply).
# Usage: sh docs/plan/slice-17/guard.sh <runs> [<guard-dirs file>]
# <runs> holds run lines (taskfiles/test262.yml: "test262-run", the slice, the path, the mode, the
# outcome, the cause; separated by tabs) of a full run. Prints the paths, sorted, one per line.
# docs/plan/slice-17/guard-calls.cases.txt is this output over the full run on ce8b09cb (3,924
# cases at the commit that wrote this); the story's acceptance compares the committed file with
# the output over the base run of the join and expects no case missing from it that passed.
# Reads nothing but its arguments. POSIX sh and awk.
set -eu
if [ $# -lt 1 ] || [ $# -gt 2 ]; then
  echo "usage: guard.sh <runs> [<guard-dirs file>]" >&2
  exit 2
fi
dirs=${2:-docs/plan/slice-17/guard-dirs.txt}
if [ ! -s "$1" ]; then
  echo "guard.sh: $1 is empty or missing" >&2
  exit 2
fi
LC_ALL=C awk -F '\t' '
  FILENAME == ARGV[1] { if ($1 != "") d[++n] = $1; next }
  $1 == "test262-run" && $2 != "17" {
    seen[$3] = 1
    if ($5 != "Passed") bad[$3] = 1
  }
  END {
    for (k in seen) {
      if (k in bad) continue
      for (i = 1; i <= n; i++) if (index(k, d[i]) == 1) { print k; break }
    }
  }' "$dirs" "$1" | LC_ALL=C sort
