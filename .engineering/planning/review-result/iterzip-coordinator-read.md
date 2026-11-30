---
format: aep.planning-md/3
id: review-result:iterzip-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit iterzip after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:iterator-concat-zip-chunks-and-windows
revision: 1
---
Coordinator's read of the unit `iterzip` (`story:iterator-concat-zip-chunks-and-windows`,
wave big-4, slice 15) after one adversary pass and one correction, 2026-11-30. Verdict:
ready to merge into the wave branch.

What the unit is. `Iterator.concat`, `Iterator.zip`, `Iterator.zipKeyed` and the
prototype methods `chunks` and `windows`, in `builtins/iterator/statics.rs`, on the
Iterator ground of the wave. Commits on the base `2c23fbee` (the wave head `b85ae4d1` with
the Iterator ground before its correction): `1f138825` (the unit), `33005a8d` (the
correction) and `f27d3095` (the wave branch at `00b595d4` taken).

Pass 1 (on `1f138825`): 11 cases, none red; 22 mutants planted.

- 13 mutants failed a test of the unit.
- 4 failed only a case of the pass: the step charge of a round of `windows` and of
  `concat`, the cap of the buffer's growth, the trace of the keys of `zipKeyed`.
- 4 failed only test262 and the pass's cases: `close_all` stopping at the first error, a
  strict mismatch that closes nothing, a shortest zip that steps past the ended iterator,
  the size limit one too high.
- 1 is equivalent: the termination guard at the top of `close_all`.

Attacked and not broken: every step of the draft for the five helpers; re-entry of `next`
and `return`; a termination in a round, in a `return` and in `padding`; the step and
memory budgets; the credit of the lists when a helper is dropped; values only a helper
holds across collections.

Correction (`33005a8d`). The pass's 11 cases are the unit's
(`crates/swell/tests/builtins_iterator_statics.rs`, 15 tests). Each round's step charge is
pinned as the steps of 110 items minus those of 10, against the same difference of a loop
in script that calls `next` by hand, so that the cost of a call cancels: 0 steps beyond
the loop for `zip`, `zipKeyed`, `chunks` and `windows`, 3 for an empty iterable of
`concat`. The buffer test asserts 448 bytes (28 values of 16 bytes) between the sizes 100
and 128. The guard of `close_all` stays, with its reason: the step charge of the loop
under it could end in a termination of another kind and replace the first. The eight
mutants that passed the unit's tests each fail a named test now.

The merge of the wave branch (`f27d3095`): three conflicts, settled by the unit in the
commit's body: the wave's list for `object/array.rs`, the places regenerated and the
sizes line set from the test's print. The wave moved after `00b595d4` (three units that
add places): the places and the sizes line are regenerated once more at the merge into
the wave branch.

Results the unit reports on `f27d3095`: default mode, the main filter 48 passed, the
library filter 63 passed, `swell-test262` 99 passed; with a collection at every safe
point 42 and 56 passed; `cargo fmt`, clippy, `host-surface-check` and
`host-requirements-check` exit 0. The part run of the story reads `test262-slice 15 203
406 0 0 203 201 2 0`: two cases (`Iterator/zip/result-is-iterator.js`,
`Iterator/zipKeyed/result-is-iterator.js`) reach `%IteratorHelperPrototype%` through
`drop` and stay red until `story:iterator-lazy-helpers` is merged. Each test alone: at
most 1.13 CPU seconds in the default mode and 0.85 with a collection at every safe point
in the gate's profile; five draft cases are ignored in the collect mode.

Not done by the unit: `task test-realm-sizes` after the correction (its first run named
three red runs of older tests), `task gate-selftest-check` and a full run of test262
(ordered not to run them).

Read by the coordinator on `f27d3095`: the reports, the pass, the diff stat against the
wave head (7 files). Not run by the coordinator: the gate and the full run. The count of
own keys of `%Iterator.prototype%` in `builtins_iterators.rs` is set by each of the three
method units and read again at each merge.
