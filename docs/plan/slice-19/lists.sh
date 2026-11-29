#!/bin/sh
# The lists of slice 19 partition the slice: every case the run counts in slice 19 is on exactly one list of
# docs/plan/slice-19/ (the story lists story-*.cases.txt, the lists of the re-read later-*.cases.txt, and the two lists
# of the close, close-passing.cases.txt and close-decided.cases.txt), or is a line of taken.tsv, and every case of a
# list is counted in slice 19 or is a line of left.tsv.
#   taken.tsv  the cases the close of slice 12 took out of slice 19 (all passing; on no list). A run made before that
#              close counts them in slice 19 (the base run of the decomposition); a run made after it does not.
#   left.tsv   the cases of a list that a run no longer counts in slice 19: the cases the closes of slices 13 to 18 took
#              into their slices by rule lines `dir <file> <slice>` and the cases excluded by `exclude-case` lines. One
#              writer, the close of slice 19 (story:slice-19-conformance-close), in the change that makes its run; the
#              decomposition writes none, so the file is empty on the plan's base. Fields, tab separated: path, the slice
#              the case went to (`19` for an excluded case, which stays counted there), the reason (`dir` or `exclude-case`).
# Usage: sh docs/plan/slice-19/lists.sh <runs> [<directory of the lists>]
# <runs> holds run lines (taskfiles/test262.yml: "test262-run", the slice, the path, the mode, the outcome, the
# cause; separated by tabs) of a full run. Prints one line per list, "<list> <cases>", then
#   missing <path>       a case of slice 19 on no list and not in taken.tsv;
#   twice <path>         a case on two lists, or twice on one;
#   listed-taken <path>  a case of taken.tsv that is on a list;
#   outside <path>       a case of a list that the run does not count in slice 19 and left.tsv does not name;
#   slice <n> lists <m> taken <t> left <k>
# with n the cases of slice 19 in the run, m the cases on the lists, t the cases of taken.tsv that the run counts in
# slice 19 and k the cases of left.tsv that the run no longer counts in slice 19 and that are on a list; and exits 1
# when it printed a line "missing", "twice", "listed-taken" or "outside", or when n - t + k differs from m. Reads
# nothing but its arguments, the lists and the two files. POSIX sh and awk.
# Over the full run on ce8b09cb (.out/test262-base/runs.tsv of the decomposition) it prints
# "slice 1072 lists 1063 taken 9 left 0" and exits 0; over a full run made after the close of slice 12 it prints
# "slice 1063 lists 1063 taken 0 left 0" and exits 0.
set -eu
if [ $# -lt 1 ] || [ $# -gt 2 ]; then
  echo "usage: lists.sh <runs> [<directory of the lists>]" >&2
  exit 2
fi
runs=$1
dir=${2:-docs/plan/slice-19}
set -- "$dir"/story-*.cases.txt "$dir"/later-*.cases.txt "$dir/close-passing.cases.txt" "$dir/close-decided.cases.txt"
for f in "$@"; do
  if [ ! -f "$f" ]; then
    echo "lists.sh: $f is not a file" >&2
    exit 2
  fi
done
if [ ! -s "$runs" ]; then
  echo "lists.sh: $runs is empty or missing" >&2
  exit 2
fi
left="$dir/left.tsv"
[ -f "$left" ] || left=/dev/null
taken="$dir/taken.tsv"
[ -f "$taken" ] || taken=/dev/null
LC_ALL=C awk -F '\t' -v runs="$runs" -v left="$left" -v taken="$taken" '
  BEGIN {
    while ((getline line < runs) > 0) {
      split(line, f, "\t")
      if (f[1] == "test262-run" && f[2] == "19") slice[f[3]] = 1
    }
    close(runs)
    while ((getline line < left) > 0) {
      split(line, f, "\t")
      if (f[1] != "") gone[f[1]] = 1
    }
    close(left)
    while ((getline line < taken) > 0) {
      split(line, f, "\t")
      if (f[1] != "") took[f[1]] = 1
    }
    close(taken)
  }
  FNR == 1 { name = FILENAME; sub(/^.*\//, "", name); order[++lists] = name }
  $1 == "" { next }
  {
    count[name]++
    m++
    if ($1 in on) { print "twice", $1; bad = 1 }
    on[$1] = name
    if ($1 in took) { print "listed-taken", $1; bad = 1 }
    if (!($1 in slice) && !($1 in gone)) { print "outside", $1; bad = 1 }
  }
  END {
    for (i = 1; i <= lists; i++) print order[i], count[order[i]] + 0
    n = 0; t = 0
    for (k in slice) {
      n++
      if (k in on) continue
      if (k in took) { t++; continue }
      print "missing", k; bad = 1
    }
    k = 0
    for (c in on) if (!(c in slice) && (c in gone)) k++
    printf "slice %d lists %d taken %d left %d\n", n, m, t, k
    if (n == 0 || n - t + k != m) bad = 1
    exit bad
  }' "$@"
