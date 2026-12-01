#!/bin/sh
# The lists of slice 15 partition the slice: every case the run counts in slice 15 is on exactly one
# list of docs/plan/slice-15/ (the story lists story-*.cases.txt and the list of the close,
# close-later.tsv, whose first field is the path), and every case of a
# list is counted in slice 15, or is a line of incoming.tsv (a case another slice's close is to
# move into slice 15; none is named on ce8b09cb, and the file is absent).
# gone.tsv (path, the slice that took the case, one reason) holds the case the close of slice 12 took out of slice 15 after this plan was
# cut: over a run made before that close (slice 15: 1,094 cases) it counts as listed, over a run made after it (1,093 cases, 2,168 runs)
# it is ignored, and the line "gone <c> counted, <n> no longer counted" says which.
# close-later.tsv holds the decomposition's lines (path, the later slice, the later parts) and the
# lines the coordinator adds when it takes a case off a story list (path, the slice or the story,
# story:<name>, that takes it, one reason), in the commit that takes it off; both count as a list.
# Usage: sh docs/plan/slice-15/lists.sh <runs> [<directory of the lists>]
# <runs> holds run lines (taskfiles/test262.yml: "test262-run", the slice, the path, the mode, the
# outcome, the cause; separated by tabs) of a full run. Prints one line per list, "<list> <cases>",
# then
#   missing <path>     a case of slice 15 on no list;
#   twice <path>       a case on two lists, or twice on one;
#   outside <path>     a case of a list that the run does not count in slice 15 and incoming.tsv
#                      does not name;
#   incoming <path>    a case of incoming.tsv the run does not count in slice 15 yet (no failure);
#   slice <n> lists <m> incoming <k>
# with n the cases of slice 15 in the run, m the cases on the lists and k the lines of incoming.tsv
# the run does not count in slice 15; and exits 1 when it printed a line "missing", "twice" or
# "outside", or when n + k differs from m. Reads nothing but its arguments and the lists. POSIX sh
# and awk.
set -eu
if [ $# -lt 1 ] || [ $# -gt 2 ]; then
  echo "usage: lists.sh <runs> [<directory of the lists>]" >&2
  exit 2
fi
runs=$1
dir=${2:-docs/plan/slice-15}
set -- "$dir"/story-*.cases.txt "$dir/close-later.tsv"
# close-into-15.tsv, the close's file of the cases of later slices that come into slice 15, counts as a
# list when it exists.
[ ! -f "$dir/close-into-15.tsv" ] || set -- "$@" "$dir/close-into-15.tsv"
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
incoming="$dir/incoming.tsv"
[ -f "$incoming" ] || incoming=/dev/null
gone="$dir/gone.tsv"
[ -f "$gone" ] || gone=/dev/null
LC_ALL=C awk -F '\t' -v runs="$runs" -v incoming="$incoming" -v gone="$gone" '
  BEGIN {
    while ((getline line < runs) > 0) {
      split(line, f, "\t")
      if (f[1] == "test262-run" && f[2] == "15") slice[f[3]] = 1
    }
    close(runs)
    while ((getline line < incoming) > 0) {
      split(line, f, "\t")
      if (f[1] != "") come[f[1]] = 1
    }
    close(incoming)
    while ((getline line < gone) > 0) {
      split(line, f, "\t")
      if (f[1] != "") out[f[1]] = 1
    }
    close(gone)
  }
  FNR == 1 { name = FILENAME; sub(/^.*\//, "", name); order[++lists] = name }
  $1 == "" { next }
  {
    count[name]++
    m++
    if ($1 in on) { print "twice", $1; bad = 1 }
    on[$1] = name
    if (!($1 in slice) && !($1 in come)) { print "outside", $1; bad = 1 }
  }
  END {
    for (g in out) if (g in slice) { on[g] = "gone.tsv"; m++; gc++ } else gn++
    for (i = 1; i <= lists; i++) print order[i], count[order[i]] + 0
    n = 0
    for (k in slice) { n++; if (!(k in on)) { print "missing", k; bad = 1 } }
    k = 0
    for (c in come) if (!(c in slice)) { k++; print "incoming", c }
    if (gc + gn > 0) printf "gone %d counted, %d no longer counted\n", gc + 0, gn + 0
    printf "slice %d lists %d incoming %d\n", n, m, k
    if (n == 0 || n + k != m) bad = 1
    exit bad
  }' "$@"
