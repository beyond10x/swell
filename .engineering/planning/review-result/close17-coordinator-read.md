---
format: aep.planning-md/3
id: review-result:close17-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit close17 after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:slice-17-conformance-close
revision: 1
---
Coordinator's read of the unit `close17` (`story:slice-17-conformance-close`, wave big-4,
slice 17) after one adversary pass and one correction, 2026-11-30. Verdict: ready to merge
into the wave branch.

What the unit is. The conformance close of slice 17, tail calls: the section
`sec-tail-position-calls` with its two omission lines in
`conformance/test262/sections.txt`, the paragraphs of the slice in section 12 of
`docs/design/engine.md`, the section line in `expected.txt`, and the read of the cases of
later slices that could come into the slice (none: `docs/plan/slice-17/close-into-17.tsv`
is empty). It changes no engine code. Commits on the base `887c437a`: `5120c2f2` (the
unit), `16ad5652` (the correction), `867fb92c` (the wave branch at `3d4ef1ef` taken) and
`a030f04e` (the position tests split into lanes).

The numbers, on the unit's full run: `test262-slice 17 35 35 0 0 35 35 0 0`, all 35 cases
pass in all 35 runs; `test262-section sec-tail-position-calls incomplete 35 35 2`; no
host requirement is pending for slice 17 and no refusal names it. The seven checks of the
story's acceptance pass.

Pass 1 (on `5120c2f2`): no defect of the engine or the runner. Nine cases written, all
green. Six findings, all sentences of the section:

- the 251 cases that pass anew were called cases of "slices delivered after 17" and split
  "besides the 34 of slice 17": slices 13 and 16 are not after 17, and the 34 are inside
  the 251 (5 of slice 13, 31 of 16, 34 of 17, 142 of 18, 39 of 19);
- a direct `eval` was listed as an omission of `tail-call-through-builtin-callee`; by the
  pinned draft it is no tail call (the call answers PerformEval before it reads
  IsInTailPosition);
- the sentence on `staging/sm/extensions/recursion.js` named one of the file's two
  recursions; `for`-`of` was said to have no rule where its rule answers false, and the
  steps of 15.10.1 for generator and async bodies were misnumbered; the cost of the
  omission `tail-call-in-construct-frame` was not stated; one sentence named
  `reentry_depth` where the bound is the smaller of `frame_depth` and `reentry_depth`.

Correction (`16ad5652`): the six sentences are set right, each checked against the pinned
draft (the clauses 20.2.3.1, 20.2.3.3, 28.1.1 and 13.3.6.2 are named for the forms of the
builtin-callee omission). The pass's cases are the unit's: `tail_calls.rs` grows from 14
to 29 tests (the statement, expression and function-kind tables in lanes, a tail call in
a function the host calls, the builtin callee forms, the construct frame, the smaller
limit, 10,000 calls under budgets), one repeat dropped, and one added for a host function
as the callee of a tail call. With a collection at every safe point the position tests
use a smaller depth with the same forms.

The merge of the wave branch (`867fb92c`): one conflict, in `expected.digest`; the unit
kept the wave's refused line and wrote the sources line again for the merged tree.
`expected.txt` differs from the wave's by the section line alone.

Results the unit reports on `a030f04e`: the filter `tail_calls` 29 passed in the default
mode and with a collection at every safe point; `test262-check` and
`test262-moves-check` pass on the merge; `cargo fmt` exits 0; `tests/main.rs` is as
generated. The heaviest new test reads 1.13 s alone in the default mode and 1.08 s with a
collection at every safe point.

Not done by the unit: clippy on the test target and the lane `slow` after the
correction. Named by the unit and older than it: three tests of `tail_calls` read 1.58 s
to 3.69 s with a collection at every safe point
(`the_positions_of_a_recursion_end_where_the_draft_says` among them, over the bound of
2 s); they go to the story of the gate's test steps.

Read by the coordinator on `a030f04e`: the reports, the pass, the diff stat against the
wave head (6 files: the digest, the section line, `sections.txt`, `tail_calls.rs`,
`engine.md` and the empty candidates file). Not run by the coordinator: the gate and the
full run. For the merge: the wave's `expected.txt` moved after the unit's merge (a later
full run); the digest is written again by the next join. After the merge slice 17 enters
`conformance/slices-delivered.txt`.
