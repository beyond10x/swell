---
format: aep.planning-md/3
id: review-result:close18-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit close18: the close of slice 18, ready to merge'
relations:
- reviews: story:slice-18-conformance-close
revision: 1
---
Coordinator's read of the unit `close18` (`story:slice-18-conformance-close`, wave big-4, the
close of slice 18), 2026-11-30. Verdict: ready to merge into the wave branch.

What the unit is. One commit, `c4cc0abf` on `impl/close18`, cut at `6781c115`: section 12 of
`docs/design/engine.md`, `conformance/test262/expected.txt` and `expected.digest`, one line
of `conformance/test262/sections.txt`, and the new `docs/plan/slice-18/close-into-18.tsv`.
No engine source and no test.

What it found.

- On the base run the line of slice 18 reads `test262-slice 18 1138 1459 0 0 1138 1138 0
  0`: no case goes back to a story and none moves to a later slice. `moves.tsv`,
  `later-parts.tsv` and `close-later.tsv` are unchanged; the case of `close-later.tsv`
  (the Annex B case of `TypedArrayConstructors/from`) passes in both modes.
- 63 cases (112 runs) come into slice 18 from slice 19, each by a file line of the block:
  the line reads `test262-slice 18 1201 1571 0 0 1201 1201 0 0` and that of slice 19 `860
  1592 0 0 860 838 22 0`; the total line is unchanged. All 63 are on
  `docs/plan/slice-19/later-18.cases.txt`.
- The 14 others of that list fail and stay in slice 19: 12 cases that need a real `caller`
  and 2 Annex B cases of a block function named `arguments`.
- `sections.txt`: the line `omit ... var-binding-of-block-functions section-12-slice-18` is
  removed, and one omission is new under the same section,
  `arguments-named-block-function-in-arrow-function`, with the token `decision-3`.

Two deviations from the brief, both taken as the unit wrote them.

- The new omission has the token `decision-3` and not `section-12-slice-18`, and stands
  under the existing section line. The token of a slice says that the slice removes the
  line; this omission stays, as the two omissions of the tail calls do, which carry the
  same token. An `omit` line needs a declared section, and the section the brief named
  has none.
- `test/staging/sm/regress/regress-586482-5.js`, one of the 13 cases the story lists as
  needing a real `caller`, passes with `undefined` and is one of the 63. 12 cases need a
  real `caller`; the exclusion by name in slice 19 is for those 12.

The unit's checks, as it reports them: the acceptance's checks (1) to (4) and (6) exit 0;
`test262-check` prints `22 slice lines equal the design`; `test262-moves-check` prints
2,031 moved cases; the host-requirements check with 18 delivered exits 0 with 3 lines
pending, all of slice 14. Check (5), `docs/plan/slice-18/lists.sh`, exits 1 with the
close's file present: the script of the decomposition read `close-into-18.tsv` as cases
still to come. The unit left a patch in the form of slice 17's script (the close's file
counts as a list); the coordinator applies it, and the script then prints `slice 1201
lists 1201 incoming 0`.

Read by the coordinator: the report; the diff of the commit; `close-into-18.tsv` against
`later-18.cases.txt` (63 lines, all 63 on the list, each leaving slice 19); the `features:`
lines of the 63 case files in the pinned checkout (6 carry one). Three lines of the new
text of section 12 are 101 to 105 columns long.

No adversary pass: the close changes no behaviour of the engine, and its counts are held
by `test262-check` and `test262-moves-check` at every gate. Not run by the coordinator
before the merge: the gate; the next join runs it with the full run.
