# scan.awk: every case of slice 14 that the base run runs, by the story of slice 14 that is the first to hold
# every part of slice 14 the case reads, or "joint" when no one story holds them all.
# Usage: LC_ALL=C awk -v root=<test262 checkout> -f docs/plan/slice-14/scan.awk <cases>
# where <cases> holds one path per line (starting with test/), the cases of slice 14 that the full run runs:
#   LC_ALL=C awk -F'\t' '$2 == "14" { print $3 }' <runs.tsv> | LC_ALL=C sort -u
# The text read is the case with its comments taken out (a clause quoted in `info:` names functions of
# Atomics the case does not call); the harness files it includes name no function of Atomics.
# Parts, each read from the directory of the case and the names after `Atomics.` in its code:
#   core   Atomics.load, Atomics.store, Atomics.isLockFree and Atomics.pause, or a case under test/built-ins/Atomics/
#          that is in none of the two directories below (the object itself: prop-desc.js, proto.js,
#          Symbol.toStringTag.js)
#   rmw    Atomics.add, and, compareExchange, exchange, or, sub, xor, or a case under one of their directories
#   wait   Atomics.wait, notify and waitAsync, or a case under one of their directories
#   sab    the rest: SharedArrayBuffer, and the views of slice 13 over it, with no function of Atomics
# Keys, the stories of slice 14 in the order of their edges (a story holds the parts of the stories it depends on):
#   sab    story:shared-array-buffer                   holds sab
#   core   story:atomics-object-and-element-access     holds sab, core
#   rmw    story:atomics-read-modify-write             holds sab, core, rmw
#   wait   story:atomics-wait-notify-and-wait-async    holds sab, core, wait
#   joint  story:slice-14-conformance-close            a case that reads both rmw and wait
# Output, tab separated: path, key, the names read after Atomics. ("-" for none), "failed" or "passed" is not
# written: the base run fails every case of the slice.
# scan.tsv is this output over the 479 cases of slice 14 in the full run on ce8b09cb (its line "test262-slice 14
# 598 1192 112 7 479 0 479 0" equals the line of conformance/test262/expected.txt at ce8b09cb).
# The lists, each sorted (LC_ALL=C sort), read from scan.tsv:
#   story-<name>.cases.txt: LC_ALL=C awk -F'\t' '$2 == "<key>" { print $1 }' docs/plan/slice-14/scan.tsv
#   close-joint.cases.txt:  the key joint
# The cases that are not run (112 excluded, 7 not applicable) are the two lists notrun-*.cases.txt, which
# docs/plan/slice-14/not-run.sh reads against the checkout.
# The guards, the cases outside slice 14 whose every run passes in the base run (<passing>: LC_ALL=C awk -F'\t'
# '$2 != "14" { n[$3]++; if ($5 == "Passed") p[$3]++ } END { for (k in n) if (p[k] == n[k]) print k }' <runs.tsv>
# | LC_ALL=C sort), under the directories whose code the stories change:
#   guard-realm.cases.txt, the realm's globals and its harness: SharedArrayBuffer and Atomics are two more
#     intrinsics and two more globals:
#     grep -E '^test/(built-ins/(global|Object/(keys|getOwnPropertyNames|entries|values|getOwnPropertyDescriptors)|Reflect/ownKeys)|harness|language/global-code)/' <passing>
#   guard-jobs.cases.txt, the promise machinery beside the new job tokens:
#     grep -E '^test/built-ins/(Promise|AsyncFunction|AsyncGeneratorPrototype|AsyncFromSyncIteratorPrototype|Array/fromAsync)/|^test/language/(expressions/await|statements/for-await-of)/' <passing>
#   guard-async.cases.txt, every case with the flag async that passes, which the runner's end of an async case
#     judges (<meta> is .cache/inventory/meta.tsv of the checkout's inventory, the path, flags and features of
#     every file, `docs/design/engine.md` "Inventory"; its second field holds the flags):
#     LC_ALL=C awk -F'\t' 'NR == FNR { if ($2 ~ /(^|,)async(,|$)/) a[$1] = 1; next } ($1 in a)' <meta> <passing>
# Each of the three guard lists is then filtered: a case whose file names _FIXTURE, import( or import.meta
# is dropped (its run reads another file of the checkout, which a part run copies only when the case is
# copied), and so is a case whose flags in <meta> hold module. Over the base run the guards hold
# 359 (realm, 707 runs), 2,097 (jobs, 4,147 runs) and 4,877 (async, 9,542 runs) cases.
function code(path,   line, out, inblock, start, stop) {
  out = ""; inblock = 0
  while ((getline line < path) > 0) {
    while (1) {
      if (inblock) {
        stop = index(line, "*/")
        if (stop == 0) { line = ""; break }
        line = substr(line, stop + 2); inblock = 0
      } else {
        start = index(line, "/*")
        if (start == 0) break
        stop = index(substr(line, start + 2), "*/")
        if (stop == 0) { line = substr(line, 1, start - 1); inblock = 1; break }
        line = substr(line, 1, start - 1) " " substr(line, start + stop + 3)
      }
    }
    sub(/\/\/.*$/, "", line)
    out = out line "\n"
  }
  close(path)
  return out
}
BEGIN {
  FS = "\t"; OFS = "\t"
  n = split("load store isLockFree pause", a, " "); for (i = 1; i <= n; i++) part[a[i]] = "core"
  n = split("add and compareExchange exchange or sub xor", a, " "); for (i = 1; i <= n; i++) part[a[i]] = "rmw"
  n = split("wait notify waitAsync", a, " "); for (i = 1; i <= n; i++) part[a[i]] = "wait"
}
{
  p = $1; text = code(root "/" p); names = ""; core = rmw = wait = 0
  while (match(text, /Atomics\.[A-Za-z]+/)) {
    name = substr(text, RSTART + 8, RLENGTH - 8); text = substr(text, RSTART + RLENGTH)
    if (index(" " names " ", " " name " ") == 0) names = names (names == "" ? "" : " ") name
    if (part[name] == "core") core = 1; else if (part[name] == "rmw") rmw = 1; else if (part[name] == "wait") wait = 1
  }
  if (match(p, /^test\/built-ins\/Atomics\/[A-Za-z]+/)) {
    d = substr(p, 24, RLENGTH - 23)
    if (part[d] == "rmw") rmw = 1; else if (part[d] == "wait") wait = 1; else core = 1
  }
  if (rmw && wait) key = "joint"; else if (wait) key = "wait"; else if (rmw) key = "rmw"; else if (core) key = "core"; else key = "sab"
  print p, key, (names == "" ? "-" : names)
}
