---
format: aep.planning-md/3
id: review-result:iterlazy-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit iterlazy after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:iterator-lazy-helpers
revision: 1
---
Coordinator's read of the unit `iterlazy` (`story:iterator-lazy-helpers`, wave big-4,
slice 15) after one adversary pass and one correction, 2026-11-30. Verdict: ready to merge
into the wave branch.

What the unit is. `Iterator.prototype.map`, `filter`, `take`, `drop` and `flatMap` as lazy
helpers in `builtins/iterator/lazy.rs`, on the Iterator ground of the wave. Commits on the
base `3672227b` (the wave head `b85ae4d1` with the Iterator ground before its
correction): `55e2eb5f` (the unit), `c2a9afca` (the correction), `818de482` (the wave
branch at `55646990` taken), `400ffabb` (one clippy fix in a test) and `893a8a31` (the
wave branch at `cacf473f` taken).

Pass 1 (on `55e2eb5f`): 46 cases, none red; 14 mutants planted.

- 3 mutants failed one of the unit's four tests.
- 11 passed them. The step charge of a round of `map`, `filter`, `take`, `drop` (the
  final step) and `flatMap` was held by no test of the unit and by no case of test262;
  five more were held by test262 only.
- The pass called one of the 11 equivalent (the write-back of `flatMap` after its inner
  iterator ended); the correction shows it is not, with a case.

Attacked and not broken: re-entry of `next`, `done`, `value` and the callback for each of
the five; the arguments against the draft's step order; the helper protocol and the order
of closes in a chain; 16 forms of a bad inner iterable of `flatMap`; a mapper's error
against an error of `return`; terminations in a round; values only a helper holds across
collections.

Correction (`c2a9afca`). The pass's 46 cases are the unit's
(`crates/swell/tests/builtins_iterator_lazy_draft.rs`). Each round's step charge is pinned
as the steps of one round of the helper minus the steps of one round of a loop in script
that calls the source's `next` and the callback by hand, checked linear at three sizes:
2 for `map`, 1 and 2 for a `filter` round that rejects and accepts, 2 and 4 for `flatMap`
over an empty inner and over one inner value, 2 for `take`, 2 for a `drop` round after
the skips and 1 for a skip. The absolute pin of the first delivery (4 steps for a round
of `drop`) is gone. A chain deeper than the re-entry limit runs on the promised stack of
the stack helpers and no longer on a thread of its own. `flatMap` lets go of an inner
iterator that ended before it asks the outer one: a case with a `WeakRef` holds it. All
14 mutants fail a named test of the unit.

The merges of the wave branch. `818de482` (three conflicts) and `893a8a31` (six
conflicts, settled in the commit's body): the wave's lines of the requirements file with
the unit's HOST-280 line after them, the wave's `object/array.rs`, the list of test
modules written again, the places regenerated (433: the wave's 428 and the unit's five)
and the sizes line set from the test's print (`[218, 215]`), the count of own String
keys of `%Iterator.prototype%` set to 8. One test of the wave met the unit without a
conflict: `builtins_iterator_ground::iterator_constructor_clauses` gains the five names
in its first key list, in the order the realm makes them.

Results the unit reports on `893a8a31`: default mode, the main filter 129 passed and the
library filter 66; with a collection at every safe point 123 and 59; `cargo fmt`, clippy
and `host-surface-check` exit 0. `host-requirements-check` is red on one line, as
expected: the paragraph of HOST-280 is the coordinator's and enters `host-interface.md`
with the merge. The part run of slice 15 over the story's list, the guard list and the
list of the concat and zip story reads `test262-slice 15 398 796 0 0 398 398 0 0`: the
two `result-is-iterator.js` cases of `zip` and `zipKeyed`, which waited for `drop`, pass.
Each test alone before the merges: at most 0.15 CPU seconds in the default mode and 1.6
with a collection at every safe point (`reentry_flat_map`).

Not done by the unit: `task test-realm-sizes` after the correction, `task
gate-selftest-check` and a full run of test262 (ordered not to run them); the CPU
readings were not repeated after the merges. The unit ran `swell-test262` once with a
collection at every safe point, which is no lane of the gate: 7 of its 99 tests passed
60 s there; it did not read whether they do so without the unit.

Read by the coordinator on `893a8a31`: the reports, the pass, the diff stat against the
wave head (9 files, 2,576 lines added). Not run by the coordinator: the gate and the full
run. The round pins cancel the cost of a call only if a call from native code and a call
from script cost the same steps; the unit did not show that, and the pins held across two
merges of the wave.
