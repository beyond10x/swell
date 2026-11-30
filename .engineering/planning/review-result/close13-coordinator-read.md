---
format: aep.planning-md/3
id: review-result:close13-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit close13: the close of slice 13, ready to merge'
relations:
- reviews: story:slice-13-conformance-close
revision: 1
---
Coordinator's read of the unit `close13` (`story:slice-13-conformance-close`, wave big-4, the
close of slice 13), 2026-11-30. Verdict: ready to merge into the wave branch.

What the unit is. One commit, `4d53363b` on `impl/close13`, cut at `32c5b36a`: section 12 of
`docs/design/engine.md`, `conformance/test262/expected.txt` and `expected.digest`, the new
`docs/plan/slice-13/close-into-13.tsv`, and two attribute texts in
`crates/swell/src/realm/intrinsics.rs`.

What it found.

- On the base run (the join after the last unit of the slice) the line of slice 13 reads
  `test262-slice 13 3066 6088 0 0 3066 3066 0 0`: no case goes back to a story and none
  moves to a later slice. `moves.tsv`, `later-parts.tsv` and `close-later.tsv` are unchanged.
- 140 cases (273 runs) come into slice 13 from slice 19, by 134 lines of the block: the
  line reads `test262-slice 13 3206 6361 0 0 3206 3206 0 0` and that of slice 19
  `923 1704 0 0 923 901 22 0`; the total line is unchanged.
- 14 candidates stay in their slice: 2 of slice 16 (the feature `WeakRef`), 1 of slice 18
  (the feature `IsHTMLDDA`), 11 of slice 15 (they fail at the start on a name of slice 15).
  11 more cases of slice 19 that fail at the start on a value of slice 13 are on the lists
  that wait for slice 16 (5) and slice 18 (6) and stay.
- `sections.txt` gains no line; the four outcomes a clause does not give are limits of the
  budgets, and no case of test262 reaches one.
- The walk of the realm stays at two parts: the slowest part reads 0.047, 0.046 and 0.094
  CPU seconds in the three cells (bounds 1.2, 1.6 and 2.0).
- The two variants `Intrinsic::TypedArray` and `TypedArrayPrototype` keep their mark
  `expect(dead_code)` with a reason that names no slice.

The unit's checks, as it reports them: the acceptance's checks (1) to (6) exit 0 with the
counts the story names ((5) prints 28); the 16 story lists, the four guard lists and the
joint list print no line `failing`, `regressed` or `missing`; `test262-check` prints `22
slice lines equal the design`; `test262-moves-check` prints 2,031 moved cases, the lines of
`moves.tsv`; the host-requirements check with 12 and 13 delivered exits 0 with 3 lines
pending, all of slice 14; the two `git grep` commands print nothing; clippy and `cargo fmt`
exit 0; the library tests and the walk, 470 passed.

Read by the coordinator: the report; the diff of the commit; `close-into-13.tsv` against
`docs/plan/slice-19/later-13.cases.txt` (140 lines, the same 140 paths, each leaving slice
19); the `features:` and `flags:` lines of the 140 case files in the pinned checkout (6
carry a feature: `TypedArray`, `Float16Array`, `Float32Array`, `Float64Array`,
`uint8array-base64` and `Symbol`, none of a slice delivered after 13). One line of the new
text of section 12 is 136 columns long.

No adversary pass: the close changes no behaviour of the engine, and its counts are held
by `test262-check` and `test262-moves-check` at every gate. Not run by the coordinator
before the merge: the gate; the next join runs it with the full run.
