#!/bin/sh
# The cases of slice 14 that no run line holds, read against the pinned test262 checkout: the 112 cases
# that include atomicsHelper.js (they start agents with $262.agent; the design's exclude-include line
# `exclude-include atomicsHelper.js agents`, open item B) and the 7 cases with the flag CanBlockIsTrue
# (not applicable while [[CanBlock]] of the agent is false), each list of this directory equal to the
# cases of the checkout that name it. Together with the 479 cases of the run lines
# (docs/plan/slice-14/lists.sh) they are the 598 cases of the slice.
# Usage: sh docs/plan/slice-14/not-run.sh <checkout> [<directory of the lists>]
# <checkout> is .cache/test262/<commit of conformance/test262/PIN>. Prints "agents <n>" and
# "can-block <n>" and exits 1, after a line "differs <list>", when a list is not the sorted set of the
# paths (starting with test/) of the checkout's files that name the harness file or the flag, or when a
# count is not 112 and 7. POSIX sh and grep.
set -eu
if [ $# -lt 1 ] || [ $# -gt 2 ]; then
  echo "usage: not-run.sh <checkout> [<directory of the lists>]" >&2
  exit 2
fi
root=${1%/}
dir=${2:-docs/plan/slice-14}
status=0
found=$(cd "$root" && grep -rlE '^includes:.*atomicsHelper\.js|^ *- *atomicsHelper\.js' test | LC_ALL=C sort)
if [ "$found" != "$(cat "$dir/notrun-agents.cases.txt")" ]; then
  echo "differs notrun-agents.cases.txt"
  status=1
fi
printf 'agents %s\n' "$(printf '%s\n' "$found" | grep -c .)"
[ "$(printf '%s\n' "$found" | grep -c .)" = 112 ] || status=1
flagged=$(cd "$root" && grep -rlE '^flags:.*CanBlockIsTrue|^ *- *CanBlockIsTrue' test | LC_ALL=C sort)
if [ "$flagged" != "$(cat "$dir/notrun-can-block.cases.txt")" ]; then
  echo "differs notrun-can-block.cases.txt"
  status=1
fi
printf 'can-block %s\n' "$(printf '%s\n' "$flagged" | grep -c .)"
[ "$(printf '%s\n' "$flagged" | grep -c .)" = 7 ] || status=1
exit "$status"
