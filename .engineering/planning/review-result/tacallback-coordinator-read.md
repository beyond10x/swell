---
format: aep.planning-md/3
id: review-result:tacallback-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit tacallback after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:typed-array-callback-methods
revision: 1
---
Coordinator's read of the unit `tacallback` (`story:typed-array-callback-methods`, wave
big-4, slice 13) after one adversary pass and one correction, 2026-11-30. Verdict: ready to
merge into the wave branch.

What the unit is. `every`, `some`, `forEach`, `reduce` and `reduceRight` of
`%TypedArray%.prototype`, in `builtins/typed_array/callbacks.rs`, on the typed array ground
of the wave. Commits on the base `faebee43` (the wave branch at `1844b324` with the ground
before its correction): `f2c95280` (the unit), `e1562373` (the correction) and `3aa7b6f3`
(the corrected ground and the wave branch taken).

Pass 1 (on `f2c95280`): 14 cases, none red; 11 mutants planted.

- 3 behaviour mutants failed one of the unit's three tests: `every` answering at the first
  true, `reduceRight` starting at `length`, the index off by one.
- 6 failed only a case of the pass: `some` never stopping, `thisArg` passed to the callback
  of `reduce`, the mark not released on the error path, `reduce` of length 0 with an
  initial value throwing, an `undefined` initial value counted as absent, and the charge
  of the first element of a `reduce` without an initial value removed.
- 2 pass every test in both modes and no script can turn them red: the accumulator in a
  local, and the typed array not kept. The pass names the safe points of the engine and
  shows that none lies between a callback's answer and the next call.

Attacked and not broken: the order of the clause's checks; a callback that shrinks, grows
or detaches the buffer; length-tracking arrays; the arguments and `this` of every form;
`-0` and NaN of Float32 and Float64; callbacks of every kind (bound, a Proxy, a host
function) with a collection at every safe point; the step and the memory budget; the shape
of the five functions.

Correction (`e1562373`). The pass's 14 cases are the unit's, as 8 tests (the two cases on
the first-element charge joined; the six walks to the step budget joined into the story's
test, which walks all seven forms over 2^16 elements under 2^12 steps). The module's doc
comment names the two keeps and the roots that hold their values. `callbacks.rs` changes
in that comment only. 9 mutants each fail a named test of the unit.

Results the unit reports on `e1562373`: the unit's filter 11 passed in both modes; the
tests of `builtins_symbol_values` 12 passed; clippy and `cargo fmt` exit 0; the part run of
the story reads `passed 3252 bound 3252 B 3012 F 240 R 0` (all 240 cases of the list). Each
test alone: at most 0.25 s in the default mode and 1.15 s with a collection at every safe
point (wall seconds of a run with one test thread; no CPU reading was taken); the file
whole 0.69 s and 4.1 s. The collect rule keeps 654 tests on the unit's branch (652
before).

`task test-realm-sizes` on `f2c95280` (the realm with 5 places more): 14 red runs, all in
tests older than the unit, each in the list of the realm-room story or of the ground's
correction.

Not done by the unit: the mutant that removes both charges of an element was not run again
after the correction (the unit's first report shows it red in
`each_element_of_a_callback_walk_charges_its_step`); an `[[IsHTMLDDA]]` object as the
answer of a callback; `task test-realm-sizes` after the correction (no place changed).

Read by the coordinator: the reports, the pass, the diff stat of the correction (3 files).
Not run by the coordinator: the gate and the full run. The places file and the sizes line
are regenerated at the merge into the wave branch, since eleven units add places beside
this one.
