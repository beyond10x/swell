#!/bin/sh
# scan.sh: every case of slice 16 by the story of slice 16 that is the first to hold every part of
# slice 16 the case reads. A read-only script: it runs without `slot`.
# Usage: sh docs/plan/slice-16/scan.sh <test262 checkout> <runs>
# <runs> holds run lines of a full run (taskfiles/test262.yml: "test262-run", the slice, the path,
# the mode, the outcome, the cause; separated by tabs). Prints, tab separated, one line per case
# the run counts in slice 16, in path order: the path, the key, the parts the case reads, "passed"
# or "failed" (every run passes, or one does not).
# The text scanned is the case's own text after its front matter (the part after the line that
# ends with "---*/"), with the words of line comments left in (a comment that names WeakRef is
# read as a mention, which only moves a case to the close). Parts:
#   weak-ref   a case under test/built-ins/WeakRef/, or one whose text has the word WeakRef
#   registry   a case under test/built-ins/FinalizationRegistry/, or one whose text has the word
#              FinalizationRegistry
#   typed      the text names Int8Array, Uint8Array, Uint8ClampedArray, Int16Array, Uint16Array,
#              Int32Array, Uint32Array, Float32Array, Float64Array, BigInt64Array or
#              BigUint64Array (slice 13: binary data)
# Keys, the stories of slice 16 in the order of their edges (there is no edge between the first
# two, and the close has none to them, since it is the last of the slice):
#   weak-ref   story:weak-ref-and-kept-objects           a case that reads weak-ref and nothing else
#   registry   story:finalization-registry-and-cleanup-jobs   a case that reads registry and nothing else
#   joint      story:slice-16-conformance-close          a case that reads weak-ref and registry
#   typed      story:slice-16-conformance-close          a case that reads typed (the close checks it
#                                                        once slice 13 is delivered)
# A case that reads typed takes "typed" before any other key.
# The lists, each sorted (LC_ALL=C sort), read from scan.tsv:
#   story-weak-ref.cases.txt, story-registry.cases.txt, story-close.cases.txt:
#     LC_ALL=C awk -F'\t' '$2 == "<key>" { print $1 }' docs/plan/slice-16/scan.tsv
#     (story-close.cases.txt takes the key joint; close-slice-13.cases.txt takes the key typed)
# lists.sh checks that they partition the slice.
set -eu
if [ $# -ne 2 ]; then
  echo "usage: scan.sh <test262 checkout> <runs>" >&2
  exit 2
fi
root=$1
runs=$2
LC_ALL=C awk -F '\t' '$1 == "test262-run" && $2 == "16" {
    if (!($3 in seen)) { seen[$3] = 1; order[++n] = $3; state[$3] = "passed" }
    if ($5 != "Passed") state[$3] = "failed"
  }
  END { for (i = 1; i <= n; i++) print order[i] "\t" state[order[i]] }' "$runs" | LC_ALL=C sort |
while IFS='	' read -r path state; do
  file="$root/$path"
  if [ ! -f "$file" ]; then
    echo "scan.sh: $file is not a file" >&2
    exit 1
  fi
  awk -v path="$path" -v state="$state" '
    BEGIN { body = 0; w = 0; r = 0; t = 0 }
    body {
      if ($0 ~ /(^|[^A-Za-z0-9_$])WeakRef([^A-Za-z0-9_]|$)/) w = 1
      if ($0 ~ /FinalizationRegistry/) r = 1
      if ($0 ~ /(Int8|Uint8|Uint8Clamped|Int16|Uint16|Int32|Uint32|Float32|Float64|BigInt64|BigUint64)Array/) t = 1
    }
    /---\*\/[ \t]*$/ { body = 1 }
    END {
      if (path ~ /^test\/built-ins\/WeakRef\//) w = 1
      if (path ~ /^test\/built-ins\/FinalizationRegistry\//) r = 1
      parts = ""
      if (w) parts = parts "weak-ref "
      if (r) parts = parts "registry "
      if (t) parts = parts "typed "
      key = "weak-ref"
      if (r && !w) key = "registry"
      if (r && w) key = "joint"
      if (t) key = "typed"
      printf "%s\t%s\t%s\t%s\n", path, key, parts, state
    }' "$file"
done
