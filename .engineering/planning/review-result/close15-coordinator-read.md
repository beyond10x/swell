---
format: aep.planning-md/3
id: review-result:close15-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit close15: the close of slice 15, ready to merge'
relations:
- reviews: story:slice-15-conformance-close
revision: 1
---
Coordinator's read of the unit `close15` (`story:slice-15-conformance-close`, wave big-4, the
close of slice 15), 2026-11-30. Verdict: ready to merge into the wave branch.

What the unit is. One commit, `e38ba3fb` on `impl/close15`, cut at `6781c115`: section 12 of
`docs/design/engine.md`, `conformance/test262/expected.txt` and `expected.digest`, and the
new `docs/plan/slice-15/close-into-15.tsv`. No engine source and no test.

What it found.

- On the base run the line of slice 15 reads `test262-slice 15 1093 2168 0 0 1093 1093 0
  0`: no case goes back to a story and none moves to a later slice. The 11 joint cases of
  `close-later.tsv` pass in their 22 runs and the 122 held cases in their 233.
- 211 cases (421 runs) come into slice 15 from slice 19, by 152 lines of the block (six
  directory lines and 146 file lines): the line reads `test262-slice 15 1304 2589 0 0 1304
  1304 0 0`; the total line is unchanged. They are the whole list
  `docs/plan/slice-19/later-15.cases.txt`: 164 cases of `test/staging/sm/Iterator/` and 47
  of `test/staging/explicit-resource-management/`.
- 81 candidates stay out: 24 by a feature or flag of a later slice (`host-gc-required` 15,
  `IsHTMLDDA` 7, `WeakRef` 2), 57 that fail at the start on a part of slice 13 or 18.
- `sections.txt` gains no line; the limits of the buffers and of the stacks end in a
  budget termination, and no case reaches one. `Iterator.prototype.join` stays excluded
  as stage 3.
- The acceptance's `grep` for `slice 15` in the sources prints 7 lines and not 0; none
  names slice 15 as a future (two say what was lifted, four say what an item is, one is a
  message in a test).

The unit's checks, as it reports them: checks (1) to (4) exit 0; `check.sh` of each of the
ten story lists and the two guard lists exits 0; `test262-check` prints `22 slice lines
equal the design`; `test262-moves-check` prints 2,031 moved cases; the host-requirements
check with 15 delivered exits 0 with 3 lines pending, all of slice 14, and HOST-280 to
HOST-283 are `test` lines. Check (5): `docs/plan/slice-15/lists.sh` over the run after the
close prints `slice 1304 lists 1093 incoming 0` and exits 1 with 211 `missing` lines, the
lines of the close's file; the script does not count that file as a list. The coordinator
sets the script right after the merge, as for slice 18.

Read by the coordinator: the report; the diff of the commit; `close-into-15.tsv` against
`later-15.cases.txt` (211 lines, the same 211 paths, each leaving slice 19); no path is
also in the file of the close of slice 18; the `features:` lines of the 211 case files in
the pinned checkout (`explicit-resource-management` 47, `globalThis` 2, no other).

At the merge: the close of slice 18 is on the wave branch and took 63 other cases of
slice 19. The coordinator joins the two in section 12 and in `expected.txt`: slice 19
counts 649 cases and 1,171 runs after both, 22 of the cases failing.

No adversary pass: the close changes no behaviour of the engine, and its counts are held
by `test262-check` and `test262-moves-check` at every gate. Not run by the coordinator
before the merge: the gate; the next join runs it with the full run.
