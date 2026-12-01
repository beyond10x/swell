---
format: aep.planning-md/3
id: review-result:close12-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit close12 after one adversary pass: ready to merge'
relations:
- reviews: story:slice-12-conformance-close
revision: 1
---
Coordinator's read of the unit `close12` (`story:slice-12-conformance-close`, wave big-3,
slice 12) after one adversary pass, 2026-11-29. Verdict: ready to merge into the wave
branch.

What the unit is. The close of slice 12, `bigint`: the paragraphs and numbers of section
12 of `docs/design/engine.md`, six lines of the block that take 10 cases into the slice,
their list `docs/plan/slice-12/close-into-12.tsv`, two `omit` lines of
`conformance/test262/sections.txt` for the limit of the bits of a BigInt, and the expected
file of the full run with its digest. One commit, `ffa8c44e`, on the base `ce8b09cb`: 5
files, 87 lines added and 12 removed. No code and no test changed.

What the close found. Every one of the 381 cases of the slice passes in every one of its
760 runs on the base, so no case moves to a later slice. 12 cases of slices delivered
after 12 failed at the start of the slice and pass now. 10 of them hold no part of a later
slice and come in: 1 from slice 15 and 9 from slice 19. Two stay where they are by a
`feature` line of slice 15. The slice reads `test262-slice 12 391 779 0 0 391 391 0 0`,
slice 15 `1093 2168 0 0 1093 86 1007 0`, slice 19 `1063 1977 0 0 1063 608 453 2`, and
`test262 total 53801 8982 7 44812 38722 6088 2` does not change.

Pass 1 (on `ffa8c44e`): no blocker, three notes. The adversary derived with scripts of
its own, from the three sets of run lines and the pinned checkout: the same 12 candidates
and the same 10; that each of the six new lines of the block has no longer line under its
prefix and no tie; that all 44,812 cases resolve to the slice their run line names; every
number of the added lines; that the 39 negative cases of the slice fail to parse on the
lexer's own errors; and that all 952 failing cases of later slices that name BigInt fail
first on a part of a later slice (typed arrays, `ArrayBuffer`, `DataView`, `Atomics`,
`SharedArrayBuffer`, `escape`).

The three notes and what becomes of each:

- A sentence of the added paragraph said "12 cases of other slices" where it means the
  slices delivered after 12 (1,271 cases of slice 11 also pass anew). The coordinator
  corrects the sentence on the wave branch after the merge.
- Check (4) of the acceptance accepts a line of `close-into-12.tsv` for a path that is in
  no run, and a list cut short; no step of the gate reads the file. This is the form of
  the list of slice 11 too, and the draft
  `story:a-close-check-compares-the-incoming-lines-with-the-block` in the backlog asks for
  the check. No change in this unit.
- The comparison of the expected file in the acceptance leaves out the slice lines of 15
  and 19, since they give cases to 12; a lower count of passing cases there would not
  print. Check (3) holds every run that passed at the start, and the closes of slices 15
  and 19 hold their own lines. No change.

After the merge the coordinator adds `12` to `conformance/slices-delivered.txt` and names
the slice in the wave plan.
