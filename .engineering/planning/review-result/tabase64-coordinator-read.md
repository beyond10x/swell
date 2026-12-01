---
format: aep.planning-md/3
id: review-result:tabase64-coordinator-read
kind: review-result
status: active
title: 'Coordinator''s read of the unit tabase64 after one adversary pass and one correction: ready to merge'
relations:
- reviews: story:uint8-array-base64-and-hex
revision: 1
---
Coordinator's read of the unit `tabase64` (`story:uint8-array-base64-and-hex`, wave big-4,
slice 13) after one adversary pass and one correction, 2026-11-30. Verdict: ready to merge
into the wave branch.

What the unit is. The six base64 and hex functions of `Uint8Array`, in
`builtins/typed_array/base64.rs`, on the typed array ground of the wave. Commits on the
base `faebee43` (the wave branch at `1844b324` with the ground before its correction):
`ab4e98ca` (the unit), `8b90a6bd` (the correction) and `139660cc` (the corrected ground and
the wave branch taken).

Pass 1 (on `ab4e98ca`): 11 cases, one red; 20 mutants planted, each failed a case of the
pass (17 at once, three after the pass widened its own cases).

- The red case: `toBase64` and `toHex` did not compare their text with
  `Limits.string_length`. With a limit of 1,024, `new Uint8Array(1024).toHex()` (2,048
  units) answered a String where `'x'.repeat(1025)` is a `RangeError`.
- A note: the decoders charge their list from the length of the input before the walk, so
  an invalid String over the budget's room ends the run where the clause ends in a
  `SyntaxError`.
- A note: `setFromBase64/subarray.js` and `setFromBase64/trailing-garbage.js` of the
  pinned test262 fail on the base, since they call `subarray` and `fill`.

Attacked and not broken: the decoders against a model written from the pinned draft
(2,100 random base64 cases, 1,500 hex cases, every length to 512, every final sextet in
the three modes, round trips of the encoders); the order of the clause through logging
getters, with getters that detach or resize; the faults (none reachable); the memory
budget in bands of 16 KiB; an error path giving its charge back; getters that churn the
heap with a collection at every safe point; one step a unit read; the shape.

Correction (`8b90a6bd`). Both encoders check the length of their text after the clause's
last read and before the list is charged (a `RangeError`, nothing charged, no step a
byte; an empty text at a limit of 0 is no error). Three tests hold it: at the limit and
one unit over, for `toHex`, `toBase64` and `omitPadding`; after the option getters; no
step and an equal heap after 100 throws. The pass's cases are the unit's (20 tests; five
of them split for the CPU bounds, with counts a mode). 23 mutants each fail a named test
in the default mode; two of them (a list of half the size) fail by a fault. The two notes
are sentences of the module's doc comment.

Results the unit reports on `8b90a6bd`: the filter of `uint8_array_base64` and
`builtins_symbol_values` 32 passed in the default mode and 31 with a collection at every
safe point; clippy and `cargo fmt` exit 0; the part run reads
`passed 3077 bound 3077 B 3012 F 65 R 0`. CPU seconds of each test alone (user plus
system): at most 0.47 in the default mode, 2.49 for the file; at most 0.38 with a
collection at every safe point, 2.29 for the file. The collect rule keeps 653 tests (652
before the correction).

Not done by the unit: the full counts (`SWELL_FULL_COUNTS=1`) were not run; the sweep of
the final sextet runs `setFromBase64` on a target of length 0 where the pass took 9 (the
decode of the last chunk is read through `fromBase64`); `task test-realm-sizes` after the
correction (no place changed).

Read by the coordinator: the reports, the pass, the diff stat of the unit (6 files). Not
run by the coordinator: the gate and the full run. The places file, the sizes line and
the count of the collect rule are regenerated at the merge into the wave branch, since
eleven units add places beside this one.
